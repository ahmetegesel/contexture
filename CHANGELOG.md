# Changelog

All notable changes to contexture are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html): a major bump breaks existing artifacts, a minor bump adds sections or features, and a patch bump fixes wording.

## [0.94.5] - 2026-12-15

PATCH: a fresh format 1 checkout whose runtime anchor or placed entries are missing could compose its layer but then refuse every record and data verb with `ERR_DRIVER_NOT_FOUND`, and Windows had no reachable boot-time repair. Explicit `ctx compose` now repairs the drawer's runtime after a successful default composition from the running binary when the anchor or any of the seven placed entries is missing or unusable: on unix the anchor must be an absolute link to, or a plain regular, searchable file and each entry must resolve to a searchable file; on Windows the anchor and each entry must be regular nonempty files, so zero-byte files are repaired. A complete seven plain-copy layout with no anchor normalizes to the anchor shape, while a ready runtime or a complete plain runtime with an anchor is left alone. `--check`, help, usage refusals, format 0 drawers, and failed compositions write no runtime, success stays silent so existing compose stderr stays byte for byte, and a repair failure prints one rc 2 stderr line naming the runtime anchor and remedy. Existing Windows anchors are checked structurally and not upgraded by compose, so replacing the binary still uses the manual copy and re-link step, and the release stays scoped to the user path through `ctx compose`, not `ctx migrate` early repair. No record field, law, command, configuration key, or extension payload changes; a v0.94.4 drawer needs no migration and the shipped extension versions stay (docs-discipline 1.14.0, ast-doc-graph 1.8.0, git 1.1.2, starter-rhythms 1.1.2, toolchain-filters 1.2.0).

The upgrade path from v0.94.4: install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose` in the workspace; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.94.5` and reinstall only if a version moved (none did). The Windows assets follow the paired `v0.94.5-windows` tag after both hosted Windows rows read green at the tagged commit.

### Fixed

- Explicit `ctx compose` repairs a not-ready format 1 runtime anchor and seven placed entries from the running binary after a successful default composition, with one rc 2 line on failure and silent success.
- A complete seven plain-copy layout with no anchor normalizes to the anchor shape; a complete plain runtime with an anchor stays as it stands.
- `--check`, help, usage refusals, format 0 drawers, and failed compositions write no runtime; existing Windows anchors are checked structurally and not upgraded.

Commits in the range: 727c7cf3 (fix(engine): repair runtime anchor on explicit ctx compose) and the release commit.

## [0.94.4] - 2026-12-11

PATCH: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. A plugin restart could observe an in-flight step before the meter resolved the line: the restored loop's limit read the 100,000 fallback, so a step above it crossed and served the handoff far below the real line, as it did at total 350,549 on 2026-12-09 while the gauge resolved 575,000 a fraction later. The step path and the idle path now skip the crossing observation while the line is unresolved, log one `observe-skipped` row with the total, and never count the fallback as a crossing; the first cross waits for the resolved line. The plugin's bun suite reads 230 pass, 0 fail, 1,343 expect calls, 28 files, with two new cases (a step and an idle at line 0 do not cross; a resolved line crosses as before). The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions.

The limits: the fix was proven by the plugin's no-model tests and the suite, with the laws and governance projects and the Windows target check as the light release evidence; the full gate was waived on the human's word, as with v0.94.2 and v0.94.3. The two manual cases (the idle auto crossing and a new unit after a closed handoff) are still TODO. The live plugin here is the deployed snapshot and takes effect on the human's restart or reload. The Windows assets follow the paired `v0.94.4-windows` tag; the four hosted Windows rows at the tagged commit are its evidence, and the human may wave them as the earlier pairs were waved.

The upgrade path from v0.94.3: the base payload changes only its version stamp, so a v0.94.3 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.94.4` and reinstall only if a version moved (none did). The plugin is deployed by `harness-plugins/opencode/install-live.sh` as its README says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Fixed

- A plugin restart no longer false-crosses before the meter resolves the line: the step and idle paths skip the observation while the line is 0, log one row, and wait for the resolved line.
- The idle path's observation follows the step path's rule, so a restored loop cannot order a handoff at the fallback.

Commits in the range: 9a88ff7a (fix(opencode-plugin): skip the crossing until the line resolves) and the release commit.

## [0.94.3] - 2026-12-11

PATCH: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. The block no longer replaces the whole ten-step boot with one line: it holds and swaps only the three steps the plugin runs, the setup of step 1, the load of step 5 (the agent's own call in a fresh session, the record itself after a compaction), and the stamp of step 8, and leaves the agent's steps 2, 3, 4, 6, 7, 9, and 10 whole, so the unit and rhythm proposal, the rhythm read, the ground check, the derived move, and the lanes are the law's own words again. The held boot text becomes three per-step copies: a change to an agent's step never touches the plugin, and a change to a held step still holds the session until its copy moves. The plugin's bun suite reads 228 pass, 0 fail, 1,328 expect calls, 28 files, with the per-step holds, the gate's split, and the block's swaps pinned. The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions.

The limits: the fix was proven by the plugin's no-model tests and the suite, with the laws and governance projects and the Windows target check as the light release evidence; the full gate was waived on the human's word, and the v0.94.2 Windows pair was skipped in favor of this one. The two remaining manual cases (the auto handoff at the line and a new unit after a closed handoff) are still TODO. The live plugin here is the deployed snapshot and takes effect on the human's restart or reload. The Windows assets follow the paired `v0.94.3-windows` tag; the four hosted Windows rows at the tagged commit are its evidence, and the human may wave them as the v0.94.2 pair was waved.

The upgrade path from v0.94.2: the base payload changes only its version stamp, so a v0.94.2 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.94.3` and reinstall only if a version moved (none did). The plugin is deployed by `harness-plugins/opencode/install-live.sh` as its README says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Fixed

- The boot block swaps only the three steps the plugin runs and keeps the agent's seven steps whole, so the rhythm proposal, the rhythm read, the ground check, the derived move, and the lanes ride the source, never a paraphrase.
- The rhythm duty is back in the boot: the proposal names the unit and the rhythm, the design loop applies when nothing matches, and the move runs in the confirmed rhythm or in the design loop.
- The held texts are the loader, the three boot steps the plugin runs, and the handoff load step; a change to an agent's boot step needs no plugin move, and a change to a held step holds the session until its copy moves.

Commits in the range: 8f619d63 (fix(opencode-plugin): keep the rhythm duty in the boot line); 2dfefe12 (fix(opencode-plugin): hold only the boot steps the plugin runs); and the release commit.

## [0.94.2] - 2026-12-11

PATCH: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. A turn that issued `ctx unit load` beside another tool call, the lane dispatch shape, had its results stored as consecutive tool messages, and the replay was spliced after the load's result alone, so the sibling result was orphaned and Gemini rejected the next request with the function response and call count mismatch; the placement now follows the whole run of tool results that the load's turn left, in both the new-session branch and the stored prefix's split placement. The plugin's bun suite reads 224 pass, 0 fail, 1,290 expect calls, 28 files, with a new core test that pins the parallel turn (red before, green after) and a single-result control. The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions.

The limits: the fix was proven by the plugin's no-model tests and the suite; the two remaining manual cases (the auto handoff at the line and a new unit after a closed handoff) are still TODO. The other machine's live snapshot was hot-patched in place before this release; this patch carries the same change upstream. The live plugin here is the deployed snapshot and takes effect on the human's restart. The Windows assets follow the paired `v0.94.2-windows` tag after both hosted Windows rows read green at the tagged commit; if they have not finished, the tag is left to the human.

The upgrade path from v0.94.1: the base payload changes only its version stamp, so a v0.94.1 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.94.2` and reinstall only if a version moved (none did). The plugin is deployed by `harness-plugins/opencode/install-live.sh` as its README says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Fixed

- The replay placement follows the whole run of tool results that the agent's load turn stored: a turn with parallel tool calls keeps every call's result beside it, in the new-session branch and the stored prefix's split placement, instead of splicing the replay between the results and orphaning the rest.

Commits in the range: cc616c12 (fix(opencode-plugin): place the replay after the whole tool run); and the release commit.

## [0.94.1] - 2026-12-10

PATCH: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. A session that loaded the workspace's texts before an upgrade held as `text-loader` for its whole life, even after an app restart, because the text gate checked the workspace files once per plugin instance and the loader message gate matched any `AGENTS.md`, nested ones included. A held session now re-checks the workspace texts on its next request and clears a text hold once they match; the loader gate names only the workspace's own loader file, so a nested `AGENTS.md` a read discovered never holds a session; and the held line and the tool refusals say the session is held and name the differing text and the recovery instead of claiming the plugin is not running. The live plugin now runs from a tested snapshot deployed by `harness-plugins/opencode/install-live.sh`, so editing the development source can no longer reach a running session. The Windows Release workflow keeps the paired Windows Release out of latest. The plugin's bun suite reads 221 pass, 0 fail, 1,281 expect calls, 27 files. The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions.

The limits: the fix was proven by the plugin's no-model tests (red before, green after) and the suite; the two remaining manual cases (the auto handoff at the line and a new unit after a closed handoff) are still TODO, while the fresh session and the closed-unit continuation passed on the human's verdict. The live plugin is deployed as the snapshot at this commit; the restart is the human's. The Windows assets follow the paired `v0.94.1-windows` tag after both hosted Windows rows read green at the tagged commit; if they have not finished, the tag is left to the human.

The upgrade path from v0.94.0: the base payload changes only its version stamp, so a v0.94.0 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.94.1` and reinstall only if a version moved (none did). The plugin is deployed by `harness-plugins/opencode/install-live.sh` as its README says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Fixed

- A text hold heals: a session held with a `text-` reason re-checks the workspace files on its next request and clears the hold once they carry the held bytes, with a `guard-cleared` log, so an upgrade window needs no fresh session and no server restart.
- The loader message gate names the workspace's own loader file only; a nested `AGENTS.md` a read discovered is left alone unless it carries the held loader and never holds a session, which fixes the lane that read nested loaders under a code tree.
- The held line, `heldRefusal`, and the `/handoff` held refusal say the session is held, name the differing text and the recovery, and drop the not-running claim.
- The live plugin is a tested snapshot under `.opencode/live-contexture/`, deployed by `harness-plugins/opencode/install-live.sh`, which gates on the suite; development edits no longer reach running sessions.
- The Windows Release is published with `--latest=false`, so the paired Windows release never takes the latest mark from the main release.

Commits in the range: f894bd67 (fix(release): keep the Windows Release out of latest); 72963058 (fix(opencode-plugin): recover stale text holds, scope loader gate, and isolate live plugin); and the release commit.

## [0.94.0] - 2026-12-10

MINOR: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. The unit tools are now the plugin's door to the record: `unit_reopen` reopens a closed unit and names the load and the period-end writes without the handoff tool, `unit_load` runs every load page in one call, and `unit_bootstrap` creates a unit and loads it in one call, with `switch` moving a session to a new unit after a closed handoff; the three live behind one tool spec and one module. A closed or idle unit hands off and compacts without a stamp, and the handoff tool takes an unchanged record outright. The `/handoff` command carries its text into the fresh period as its first user message. The replay and the command text are marked synthetic, and the residual markers name the fabricated call, the pre-stamp page, and the order origin. The lane's own load is the record's first page: the lane's first request places the block and no replay, its own `ctx unit load` is the real page 1, and the plugin answers with pages 2 to the last, the rhythm, and the tree's status and takes no stamp. The plugin's bun suite reads 219 pass, 0 fail, 1,260 expect calls, 27 files. The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions.

The limits: the four manual cases of the new tools and the handoff are still TODO (a fresh session, the auto handoff at the line, the closed-unit continuation, and a new unit after a closed handoff); the lane load fix is proven live in the two lanes of this period and by the suite, and the same run found an open defect: a lane that reads nested `AGENTS.md` files under a code tree is held by the loader-basename guard and loses its block and replay for the rest of its life. The defect is recorded as an idea and is not fixed here. The plugin is installed here by the link into this workspace's OpenCode plugins folder and takes the changes on the human's restart. The Windows assets follow the paired `v0.94.0-windows` tag after both hosted Windows rows read green at the tagged commit; if they have not finished, the tag is left to the human.

The upgrade path from v0.93.1: the base payload changes only its version stamp, so a v0.93.1 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.94.0` and reinstall only if a version moved (none did). The plugin is linked into a workspace's OpenCode plugins folder as `harness-plugins/opencode/README.md` says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Added

- `unit_bootstrap`: creates the session's unit with a slug, objective, and repos, maps the session, and returns the unit's first load page, and the takeover fabricates the rest of the period around it; `switch` moves a session whose unit is closed to a new unit after the old one handed off, leaving the old unit closed.
- `unit_reopen` and `unit_load`: a closed unit's continuation reopens it, runs every load page in one call, and names the period-end writes for what happened while it was closed, without the handoff tool.
- The `/handoff` command's text: the slash arguments are kept on the loop and sent once as the fresh period's first user message when the compaction ends, before any continuation.
- The lane's own load as the record's first page: the lane's first request places the block and no replay, and the plugin answers the lane's own page 1 with pages 2 to the last, the rhythm, and the tree's status, with no stamp; the lane runs no loop.

### Fixed

- A closed or idle unit hands off and compacts: the handoff tool takes an unchanged record, and a refused stamp whose record did not move seals the period without a stamp; the next message reopens and loads the unit.
- The replay and the command text are marked synthetic, and the call message, the pre-stamp load pages, and the order's origin carry their lines.
- The unit tool family is one spec and one module, and the bootstrap is one more spec, not a third copy.

Commits in the range: 763201ec (fix(plugin): hand off a closed or idle unit without a stamp); 5907f637 (feat(plugin): reopen a closed unit and load it in one call); ca2db672 (refactor(plugin): one family for the unit tools); dfcce52c (feat(plugin): create a unit and load it in one call); 2e749139 (feat(plugin): switch a session to a new unit and harden the tool instructions); 77447a86 (feat(plugin): carry the /handoff command's text into the fresh period); 0f42917a (fix(plugin): mark the replay and the command text as synthetic); d33cf9ed (fix(plugin): mark the replay call, the pre-stamp page, and the order origin); e44a8442 (fix(plugin): let the lane's own load be the record's first page); and the release commit.

## [0.93.1] - 2026-12-09

PATCH: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. The `/handoff` trial found the idle compaction retry waiting for a continuation that a command-started handoff never sends, so a successful compaction was compacted again and the loop failed; the retry now ends on the compaction's end, and a failed loop whose stored period was built for its round and whose sealed hash equals a fresh record hash recovers to the state after the compaction without a new build or stamp, while a record that moved rebuilds the next period once. The plugin's bun suite reads 184 pass, 0 fail, 1,060 expect calls, 24 files. The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions.

The limits: the fix was proven by the plugin's no-model tests (red before, green after) and the human's trial, where the first `/handoff`'s false failure recovered and the second compacted once and the fresh period booted; no sandbox or model run was made for it. The plugin is installed here by the link into this workspace's OpenCode plugins folder and takes the fix on the human's restart. The Windows assets follow the paired `v0.93.1-windows` tag after both hosted Windows rows read green at the tagged commit; if they have not finished, the tag is left to the human.

The upgrade path from v0.93.0: the base payload changes only its version stamp, so a v0.93.0 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.93.1` and reinstall only if a version moved (none did). The plugin is linked into a workspace's OpenCode plugins folder as `harness-plugins/opencode/README.md` says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Fixed

- The idle compaction retry ends when the compaction ends, so a `/handoff` handoff compacts once with no continuation; the false failure that stopped the session's plugin acts is gone.
- A failed loop whose stored period was built for its round and whose sealed hash equals a fresh record hash recovers without a new build or stamp, and a record that moved rebuilds the next period once.
- The plugin's README carries the suite's 184 reading and the recovery, and the carried corpus doc and the live corpus doc's r7, r10, and r13 state the recovery.

Commits in the range: 3e7f05bd (fix(plugin): end the compaction wait on the compaction and recover a proven period); and the release commit.

## [0.93.0] - 2026-12-09

MINOR: the OpenCode plugin under `harness-plugins`, ours and experimental and promised to no one. The plugin's handoff is now the workspace's own law: the order is the one word `handoff`, then the composed layer's `@handoff`, `@close` and `@refresh` sections and the overlay blocks addressed to them, cut at the period's block, with only the load step swapped for the plugin's own; the `/handoff` command starts the same handoff by hand, with the record's hash kept, the same order bytes and no continuation; the wait for the tool defaults to 24 model steps; the line is a share of the model's window (57.5 percent in this workspace, 575,000 at a 1,000,000 window) with the lower of it and `lineTokens` winning, and OpenCode's native line is derived from its default 15 percent, at least 16,000 tokens free (850,000 at 1,000,000) unless `nativeLineTokens` declares it. The plugin's bun suite is wired into `bun run test`, the release gate, `test:changed` and the hosted suite job. The base payload's only change is its version stamp: no record field, law, command, configuration key, or extension payload changes, and the shipped extensions keep their versions, so this section carries no Breaking item.

The limits: no model run, sandbox run, or proof of the new order was made; the plugin's rework proof is partial and the human's trial after the release is the new order's proof. The plugin is installed here by a link into this workspace's OpenCode plugins folder and takes effect only when the human restarts OpenCode; it is not installed by `ctx init` and no guide promises it to adopters. The Windows assets follow the paired `v0.93.0-windows` tag after both hosted Windows rows read green at the tagged commit; if they have not finished, the tag is left to the human. The Windows rows and the other unix builds are hosted tested or built and unverified on a real machine.

The upgrade path from v0.92.0: the base payload changes only its version stamp, so a v0.92.0 drawer needs no migration. Install the new machine ctx and apply the tag's `base/AGENTS.md` and `base/.contexture/` payload by the normal path, then run `ctx compose`; move the official catalog pin to `ahmetegesel/contexture/extensions@v0.93.0` and reinstall only if a version moved (none did). The plugin is linked into a workspace's OpenCode plugins folder as `harness-plugins/opencode/README.md` says; nothing of OpenCode's own configuration is touched, and the restart is the human's.

### Added

- The `/handoff` command: a resting session starts the same handoff the line starts, with the record's hash kept, the same order bytes as a crossing, the handoff tool and the idle compaction after it, and no continuation, so the fresh period waits for the human's next message. Watch only, a lane, a held session, and an open handoff each get one plain line and no act.
- The order as the workspace's own law: the word, the `@handoff`, `@close` and `@refresh` sections of the composed layer, and every block of the workspace and local overlays whose heading addresses one of those three, whole and in that order, cut by the one heading read in `core/src/sections.ts`; a workspace's `handoffOrder` still replaces the body whole.
- The line as a share of the model's window: `linePercent` lowers the gauge's own line and never raises it, `lineTokens` still works, the lower wins, and OpenCode's native line is derived (15 percent of the window, at least 16,000 tokens free) unless `nativeLineTokens` declares it.
- The plugin's bun suite in the suite: `bun run test` and `bun run test:prerelease` run `bun test harness-plugins` first, `test:changed` selects its `harness-plugins` sentinel, the governance map pins the held-text sources, and the hosted macOS and Linux leg runs it before building ctx; the Windows leg does not run it.
- The plugin's guides and the carried corpus doc at this head: the order, the command, the 57.5 percent line, the derived native line, the 24 step wait, the applied wiring, ours and experimental, the guide starting in watch-only mode.

### Changed

- The plugin's held texts move to v0.92.0's boot steps and hold the handoff's one load step; the two boot lines keep the lane-in-flight duty, the tool takes no entry and names the handoff, and a handoff not made abandons after 24 steps and one repeat.
- The plugin's compilation comments, the held line's source, the block-size claim, the corpus doc's watch-only stance, and the workflow header are brought to this head.
- The suite runs in fast and heavy sets at the release gate: the `harness-plugins` bun suite, then the fast set, then the heavy set, then every vitest project; `test:fast` is the after-change gate and `test:heavy` the named minimum on a quiet host, with the measured 2026-12-09 baseline and the heavy harness hardening.
- Version 0.93.0 at `base/Cargo.toml`, the four `base/Cargo.lock` packages, the loader and the core law source; the base-only golden is recomposed on the staged base, and the official catalog default resolves at `v0.93.0`, whose tag carries `extensions/catalog` with the three archive URLs.

### Fixed

- The diff review's nine findings: the proof verifier no longer imports the removed `DEFAULT_HANDOFF_ORDER` and checks the rework's frozen order, the tool no longer promises a continuation to a `/handoff` handoff, the activation step sets the line or declares the native line, `tests/README` and `docs/testing` name the harness-plugins suite with its census allow, and the config comment, the held line, the block-size claim, the corpus doc's watch-only stance and the workflow header are corrected.
- The command's order starts at idle with no steer, the case the loop already has for an order served at idle, and only its refusals steer.
- The heavy set's migrate-sweep canary keeps its shell alive, so the release gate's positive control sees a live process: the canary had exec'd its sleep and the filter read none.

Commits in the range: 4fb393b7 (feat(ideas): port the workspace module to a Rust binary);2e160c13 (test(fixtures): port the storage fixture driver to Rust);b400cd3d (test(fixtures): gate the two new crates like the core);38ab5695 (docs(tests): speak the fixture and the ideas module as the Rust they are);4928f3ca (test(packages): answer the twin from the fixture crate's seams);67f0c1a7 (test(governance): follow the test guide's true sentence);11d9fb6e (style(fixtures): format the seam file);7f569e0d (fix(fixtures): mark the driver fixture POSIX-only and answer the part's name);8c59679e (fix(ideas): install the binary by its manifest name and keep the shell's parity);e8827f7d (test(governance): re-home the durable plants, read the fixture's Rust literals, and close the empty arm);71e97b1f (docs: true the ideas, fixture driver, and test harness guides);4e3a3dd7 (test(packages): fold the driver-module refusal into install refusals and retire driver-lifecycle-native);940a29e9 (test(engine): move the CRLF and module manifest reader cases into the crate);b0ebffc4 (test(engine): trim the crate rows the outside package and compose suites own);dbb8a9fa (test(record): move the golden, wire and audit tables to the record crate);08ad4ca0 (test(storage): move the key and reserved name matrix into keyrule);edf1ed15 (test(storage): move the data file and field grammar into datafile and fields);56a70e28 (test(storage): move the resolver card contract into card);312d9cdc (test(ctx): move the prune and rollback rows into batch_recovery);6f52a448 (test(storage): trim the records CRLF and drawer walk rows to their outside owners);5c31158f (test(engine): restore the compose lf edge and name the help strip limit);856e8016 (test(engine): assert the _module refusal and cover the described module helper);33cf1b99 (test(record): require the workspace build in the moved-table harness);23d9576d (test(record): carry the moved cases' rule ids);806a721b (test(storage): restore the field grammar's clause refusals);f8e10a97 (merge: the record table move into main);d2d73d44 (test(ctx): skip the chmod recovery cases where a mode cannot deny);94288623 (style(storage): rustfmt the moved data file and card rows);e245e622 (merge: the drivers grammar move into main);7997e24f (merge: the duplicate retirement into main);49b234c7 (test(gate): run the three extension crates in the release gate);2870707d (test(governance): read caseSkip-only files, raw win32 skips, and safe walks);6c359d31 (test(harness): create the fixture hooks folder before the placement copy);7dae522a (test(harness): track the held-groups launch, construct the installer floor, fold the last one-case driver file);9f799634 (test(instruments): add the table floors, the paged golden check and the local null controls);c139c74f (test(governance): read the record crate's Rust ids beside the vitest titles);a298d074 (test(gate): pin the extension gate exactly and floor run tests);bd220753 (docs(tests): correct the G3 count to the base cargo's 302);2b37214d (test(unit-verbs): name sh in the sweep guard's POSIX reasons);8d5a1e35 (test(support): name the root-skip guard and the shared-target plant rule);3fe1d9a9 (test(record): keep the resolver mode path under the Windows clippy);cd2f30f9 (merge: the record Windows clippy fix into main);902d7750 (test(ast-doc-graph): retire the unit rows the crate owns);5cf01a6f (test(docs-discipline): retire the read rows the crate owns);24d84c26 (test(ast-doc-graph): keep the two unique writer-output rows);56cd53a2 (test(ast-doc-graph): assert the removed doc's semantic edges are gone);d96763b6 (test(docs-discipline): assert the load-end conventions line);8810460a (merge: the extension trim into main);17475ae1 (test(support): normalize the crate citation path and state the grammar guard);83f9ce42 (test(governance): read the Rust fixture as modes and signals, not sh);9eccbe0e (merge: the instrument hardening into main);c200ea27 (test(drivers): split store-contract POSIX modes to a marked sibling);803dd242 (test(drivers): prove the Rust fixture driver on the hosted rows);99b92da6 (test(drivers): name the fixture driver with the host suffix);74f3f79f (test(harness): retry a transient snapshot publish rename);bf2f0ee4 (docs(testing): record the 2026-12-09 measured baseline);cbf8e076 (test(sets): write the fast and heavy sets and wire the release gate);322eb3ee (test(sets): map the set manifest for the changed-files census);905489cb (test(harness): bound the kill witness and prove conditional batch crash);5dbf8f15 (test(authoring): assert the python and go skeleton bytes);b3ad472f (merge: the authoring byte assertions into main);9666563a (merge: the fast and heavy sets into main);e07a6d98 (merge: the heavy harness hardening into main);39274cf4 (merge: the measured baseline into main);f5a52adb (feat(harness-plugins): rebuild the handoff on the workspace's own law); and the release commit.

## [0.92.0] - 2026-12-08

MINOR: the three extension ports and the release split. docs-discipline 1.14.0, ast-doc-graph 1.8.0 and toolchain-filters 1.2.0 run as one prebuilt Rust binary each, with no shell, awk, Node, TypeScript or sqlite3 on their shipped surfaces; their six triples build into one archive per extension on the main Release, and the catalog at the tag installs them by name, so no binary enters git. The release splits in two: the main `vX.Y.Z` tag ships the four unix archives, the four bare binaries, the three extension archives and one `SHA256SUMS` (12 files) and never waits on Windows, and a paired `vX.Y.Z-windows` tag (or `-windows.N`) ships the two Windows archives, the two bare `.exe` assets and its own `SHA256SUMS` (5 files) in a Release created with `--latest=false`, only when both Windows rows and their smoke pass; `install.sh` and `install.ps1` read a pinned tag with `--tag` and `-Tag`. Windows gains `ctx init` and `ctx migrate`: a fresh Windows workspace is set up natively, its anchor one `runtime.exe` copy with the seven entries as hard links (plain copies on a volume without hard links), and the v0.89 line's in-drawer drawers and the v0.90.1 and v0.91.0 machine drawers move. The Windows full suite runs in two shards per triple, unit-verbs 30 minutes and the rest of group A 10 on one, unit-record 20 and the rest of group B 18 on the other, inside a 45-minute job, the archive, bare asset, smoke and PowerShell installer on shard two alone. The law layer gains `lane-liveness`: a subagent lane is a live session, never a record, so a dispatch or re-dispatch reads the harness's session, the artifact the lane awaits and the time since its last journal entry, and treats a live, stuck, stopped or unknown lane by its own rule; the boot's proposal names every lane the handoff leaves in flight with its state, and the handoff names each in-flight lane with its artifact, its last entry and its session handle. It adds no record field, shape, configuration key, or command, and removes none: the ports replace extension payloads and the split changes no artifact, so this section carries no Breaking item.

The limits: the three ported extensions ship Windows binaries, but their own Windows runtime rows are unproven on a real machine; the docs, graph and filters rows stay out of the hosted Windows suite by name. A catalog, git, or archive extension source and the per machine cache are outside this release's Windows proof. The two Linux musl extension triples and aarch64-pc-windows-msvc are built by the tag's workflow and not run on a real machine. The strict hold, one Release with 16 files when it returns, waits on the Windows workspace setup and the wall. The proof run's two unix suite jobs failed on the hosted runner's disk (ENOSPC) before any code verdict; that is infrastructure, not a code red, and the release gate runs on the local staged tree.

The upgrade path from v0.91.0: install the new machine ctx with `install.sh`, or `install.ps1 -Tag v0.92.0-windows` on Windows (the bare Windows asset lives in the paired Windows Release), then apply the tag's payload tree to the drawer, copying `base/AGENTS.md` and `base/.contexture/` from the tag's tree (`git archive <tag> base/`, or a checkout that was never built), never from the platform archive or a built checkout; the core law source and the unit module's laws changed, and no `ctx migrate` step reseeds a format 1 drawer. Then run `ctx compose`. A v0.91.0 drawer needs no record or command change; `ctx migrate --dry-run` plans only the `record-format` step that stamps `record.written-by` to v0.92.0. Move the official catalog pin with `ctx extension catalog add official ahmetegesel/contexture/extensions@v0.92.0`, then `ctx extension catalog update official`; on the human's go reinstall the three ported extensions by name (docs-discipline 1.14.0, ast-doc-graph 1.8.0, toolchain-filters 1.2.0), and git and starter-rhythms keep 1.1.2.

### Added

- The three extension archives on the main Release: one job per triple builds the docs-discipline (`docs`), ast-doc-graph (`ast-doc-graph`) and toolchain-filters (`toolchain-filter`) crates on the same six triples as ctx, stages each binary at the path its manifest names, and an assemble job packs each extension folder with its manifest, its declared parts, its README and its six dist triples into `<extension>.tar.gz`; the publish attaches the three and `SHA256SUMS` covers them. The catalog's lines at the tag point at `releases/download/vX.Y.Z/<extension>.tar.gz`, the publish refuses a line naming another tag, and the release hold's count grows by the three archives (16 files when the strict hold returns).
- The separate Windows Release: a `vX.Y.Z-windows` (or `vX.Y.Z-windows.N`) tag runs the two Windows rows and their smoke and the `publish-windows` job alone, which publishes only on both rows' success, creates the Release with `--latest=false` so `releases/latest` stays the main one, and attaches the two archives, the two bare `.exe` assets and its own `SHA256SUMS`; the windows job's tag check strips the `-windows` suffix, and an extensions guard refuses an `extensions/` tree that differs from the base tag's, since an extension change needs a main release.
- `install.sh --tag` and `install.ps1 -Tag`: both read `releases/download/<tag>/<asset>` and that tag's `SHA256SUMS`, accept the `vX.Y.Z`, `vX.Y.Z-windows` and `vX.Y.Z-windows.N` shapes and refuse any other tag, refuse `--tag` with `--from`/`-From`, and name the paired Windows Release in a Windows download miss; the hosted Windows installer step proves the tagged `file://` mirror and its bad sum.
- `ctx init` and `ctx migrate` on Windows: the drive grammar, long path, reparse and writable guards, the console with the `CONIN$` prompt and the Ctrl+C handler, the anchor as one `runtime.exe` copy with the seven hard links (plain copies where hard links are refused), the format 0 step and the format 1 plan, and the Windows refusal texts; the v0.91.0 asset could not set up or migrate a Windows workspace.
- `lane-liveness` in the core law's `@subagents`, its boot step naming the in-flight lanes and their states, and the unit laws' `@handoff` line naming each in-flight lane, its artifact, its last entry and its session handle.
- The workspace overlay gains `fresh-lane-sessions`: a lane's durable context is its recipe, journal and report, so a long lane is re-dispatched in a fresh session with the same slug once the journal carries the load receipt, the decisions with the alternatives refused, the commits and the tree state, the claims the report rests on, and what was tried and abandoned; the session id is carried only by a steering message.

### Changed

- The docs plugin runs natively at 1.14.0: the 18 verb wrappers, the two point hooks, the install and uninstall scripts, `docs-io.sh` and the eight awk engines are retired with their 32 payload files and 16 test files, and the 18 commands, 4 hooks and the lifecycle run as the `docs` binary; the engine's search fan-out now runs a module's declared search command, so `ctx search` reaches a binary module's search verb.
- The code graph runs natively at 1.8.0: the index and query wrappers, the loaders, the TypeScript extractors, the schema and the probe hook are retired, the store is one derived JSON graph with oxc pinned exactly, and a host needs no bash, sqlite3, Node or TypeScript; the excerpt window follows FTS5, the store texts and the empty `--db` fallback are trued, and the Windows binaries ship though their rows are unproven on a real machine.
- The toolchain filters run as one Rust binary at 1.2.0: the five awk filters are retired, the five `# filter:` lines dispatch `bin/toolchain-filter <mode>`, the compiler-errors line keeps its legacy bytes, and the extension project drives all 11 pairs plus the ANSI strip and the notice-only false-green case through the binary.
- The Windows full suite is two shards per triple: shard one runs unit-verbs (30 minutes) and the rest of group A (10), shard two unit-record (20) and the rest of group B (18), inside a 45-minute job, with the archive, the bare asset, the smoke and the PowerShell installer on shard two alone; the two shards' union is the same 14 projects and the local `test:windows` selection is unchanged. The proof run (48010338908) read all four Windows jobs green, both triples at 2,206 passed and 981 skipped of 3,187, the slower x64 shard at 34.9 minutes inside the 45-minute job and its tail steps once per triple; the x64 unit-verbs step held at 8.7 percent margin with a 47 percent swing on the same files, so its bound keeps the headroom the earlier load-sensitive case needed.
- The release workflow and its census carry the two-tag shape and the three archives: the main publish needs the unix build and the extension assemble alone, the Windows publish needs both Windows rows, and the governance census pins each, with plants for a main publish waiting on Windows, a Windows Release without both rows, a Release made latest, a missing strip, guard, sums, catalog check or extension triple.
- Version 0.92.0 at `base/Cargo.toml`, the four `base/Cargo.lock` packages, the loader and the core law source; the base-only golden is recomposed on the staged base, and the official catalog default resolves at `v0.92.0`, whose tag carries `extensions/catalog` with the three archive URLs.

### Fixed

- The docs module's `replace`, `ids` and `remove` reach the whole corpus where the shell stopped at its first changed repo; a replace count past the shell's integer range refuses instead of writing, a rename whose path holds a space keeps the path whole, and an invalid regex matches nothing on every source the shell's awk refused.
- The docs extension's manifest drops its `sh` and `awk` needs and its probe line, since the binary and its lifecycle hook answer readiness; the real-catalog test reads the empty needs list and the ready probe.
- The code graph's excerpt window, its store texts, its empty `--db` fallback and its help and README texts are trued, and its r14 and r15 corpus rules state the JSON store, the FTS5-following excerpt and the in-process answers with no sqlite3.
- The Windows workspace: `ctx migrate` names the five uninstalled extensions in its plan and its usage, `ctx init` settles a killed landing and refuses a target or its runtime anchor past 259 characters, and the anchor and drive refusals carry their own lines.
- The help hook's wall clock bound moves from 5 s to 20 s: the x64 shard starved the planted hook past 5 s with the help census's fan-out already at one hook verb at a time (run 48039190048), and the engine's slow-hook case proves the stop, the table alone and its warning at the new bound.
- The payload table's LF case expects the root `.gitattributes` line and the marked LF block the repository carries, where it still expected the pre-1dcd1152 one-line file; the case title names the block.
- The full suite's raw group kills are guarded by the target's parent: a delayed watcher or the file sweep kills only while the target is still the worker's child, so a pid reused after its leader exited no longer stops an unrelated case (the 604 ms SIGKILL of a packages/authoring case under the full gate); `exec.sweep` leaves and names a group whose leader is gone, the product's own policy.
- The toolchain filter's compiler-errors false-green line keeps the legacy awk bytes, and a planted defect on the `go-test` fail branch reads red in the crate test and the extension project.

Commits in the range: e88f9b40 (test(harness): guard a raw group kill against a reused pid); 663bf133 (merge: main's fresh-lane-sessions rule into the release integration branch); 83b30dfb (docs(workspace): resume long lanes in a fresh session); e772a99b (docs(changelog): name the census key fix commit); 23777c7b (test(governance): key the payload case paths on every host); 75d31f00 (docs(changelog): name the authoring budget commit); 0caa0703 (test(packages): give the authoring verbs a budget beside the heavy driver cases); b0ec4d28 (docs(changelog): name the phase D final and the integrated fixes); 2cd42411 (test(windows): give the two starved core-verb calls a named budget); 15968f63 (merge: the Windows phase D final at fae4d96e into the release integration branch); fae4d96e (test(windows): the LF half-block case names the host engine entry); ff132de7 (test(toolchain-filters): prefer the suite-built release binary); 984fc060 (test(drivers): pin the resolver verdict inputs before the cache probe); f6f1234a (test(windows): align the staged shell-era fixture and its format 0 assertions); 84078bd8 (docs(changelog): name the help hook bound and the lock fix commits); d7656e6d (test(unit-verbs): skip the docs extension tree on the Windows verb census); 27d6f30e (fix(engine): bound a help hook at 20 s for the loaded x64 shard); 316e2e30 (merge: the x64 lock race fix into the release integration branch); 8d5297e4 (fix(storage): name a lock holder's start time so a reused pid reads dead); 4dec43e4 (docs(windows): re-measure the POSIX-only marked-file count); cb0f9600 (test(windows): stage the five-installed shell-era drawer from a fixture); 2f8abf6f (test(engine): log the lock race round walls and the planted pid); 4f67c88f (docs(windows): the POSIX-only paragraph drops the init follow-up promise); d333ea44 (docs(changelog): name the payload table LF fix and its commit); 37b4c1d2 (test(governance): expect the root attributes line and the marked LF block); 968b49a5 (test(windows): run the tag archive's tar inside the sandbox with a relative name); f548357e (docs(changelog): name every commit in the release range); 6e456701 (test(suite): build and place the extension binaries a fresh tree lacks); 54c0e291 (fix(release): pack each extension payload tree with its six dist triples); 26e1385c (fix(governance): pin the ship breath and the installer line on the merged tree); 60a70d50 (merge: the wall cut final into the release integration branch); ecf3828f (docs(release): carry the two-tag split and the extension archives through the guides and the changelog); 240aa0f9 (merge(main): the lane-liveness law change into the release integration branch); e3271096 (feat(release): stage the extension archives and the two-tag split at 0.92.0); 7d52f457 (docs(laws): check a lane's liveness before dispatch); f09bef43 (merge: the wall cut final, the two-shard Windows suite, into the release integration branch); 3a4de201 (merge: the Windows phase D final into the release integration branch); 69811e04 (test(governance): pin the censuses and port expectations on the merged tree); 978f6b2c (test(windows): make the migrate fixtures and expectations run on the Windows rows); 4ef70c96 (merge: the code graph port into the release integration branch); 9ce42743 (test(governance): bound the help census fan-out around the hook); be19d705 (merge: the docs plugin port into the release integration branch); 57ffdec8 (merge: the toolchain filters port into the release integration branch); c937c430 (fix(docs): report the readiness answer from the install hook); abb68fbe (fix(ast-doc-graph): harden the cutover's excerpt, walk stamp and env after review); 153125fb (merge(win-d): phase B's af487c2c and the Windows migrate review's 305bea2c); 645fc30f (refactor(engine): report a declared search program's refusal without a write); 992b205d (fix(engine): run a module's declared search command in the fan-out); 11d4f608 (fix(ast-doc-graph): name the shipped query verb in the binary usage); e8384216 (Merge branch 'unit/code-graph-phase-6' into unit/code-graph-phase-7); 33aaa329 (docs(ast-doc-graph): state the store's old graph.db and the Windows proof boundary); 82e71e75 (refactor(ast-doc-graph): cut over to the binary at 1.8.0); 850d473d (fix(ast-doc-graph): keep the store test module at the file end); 7fa8bc34 (test(governance): shrink the shell censuses with the docs shell); bba8a477 (fix(ast-doc-graph): harden the phase 6 surface after review); 305bea2c (merge(win-init): phase B's final HEAD af487c2c into the Windows migrate review); 2cd58d81 (refactor(docs): retire the shell programs and the eight awk engines); 4db0b3dd (merge: the docs phase E review's final HEAD into the docs phase F branch); 8e54762c (fix(ast-doc-graph): sweep a killed run's store temp and mount); 295c90f8 (fix(docs): harden the change-aware verbs against the shell); a706d332 (fix(ast-doc-graph): keep the shell engine private until the cutover and hold the censuses); 0655d6ee (test(ast-doc-graph): drive the 152 cases through the shipped binary); 606679e2 (docs(windows): name the supported act and the anchor re-point); b49339ff (merge: the phase 5 review into the code graph phase 6); 1082fad7 (feat(ast-doc-graph): ship the binary surface and drive the tests through it); 528bb2e3 (test(docs): rebind the oracle to captured answers and teach the censuses the payload); af487c2c (test(governance): follow the settle's moved write line in the native census); f233f8a8 (merge: the phase 4 review into the code graph phase 5); 6835c7e6 (fix(ast-doc-graph): harden the phase 5 freshness and delta after review); 8f85cd4b (docs(onboarding): name the Windows init act, not the phase); c1e6b1bc (test(governance): keep init.rs in the promise-free list); 8517394b (fix(init): read the shell era by the engine entry and settle by time); 2ef66013 (docs(windows): the v0.91.0 limit is init and migrate); ebc0a773 (docs(windows): the five uninstalled in scope and the copy fallback); 2687a8d7 (test(governance): catch the follow-up promise in the census); 0770ca27 (fix(migrate): name the Windows five in the plan and the usage); 19440570 (feat(docs): point the manifest at the six binaries and the lifecycle); f6752c4f (merge: the phase 4 review into the code graph phase 6); aa2ee417 (merge: the docs phase E port (check, gate, nudge) into the docs phase F branch); c658bfec (feat(docs): port the lifecycle and true the surface texts); dae582c0 (test(windows): pin the supported act and the smoke's hosted workspace proof); 22fe3580 (fix(docs): keep the Windows build green on the byte argument helpers); 4b496f5f (docs(windows): name the supported workspace act and the Windows runtime shape); 1d206494 (merge: the phase D review's final HEAD into the docs phase E branch); 9fce5f75 (feat(docs): port the check, gate and nudge verbs); eaf0f9c9 (fix(ast-doc-graph): harden the query parity after review); e22bc7f5 (fix(ast-doc-graph): keep a quiet delta's warnings and skip its write); 6abc6bab (merge: the phase 3 review into the code graph phase 5); 8d5e0317 (feat(ast-doc-graph): port the delta and the freshness check); ea9f4bf6 (merge: the phase D review's final HEAD into the docs phase F branch); a4136597 (merge review-graph-phase-3 c9d3cced into unit/code-graph-phase-4); c9d3cced (fix(ast-doc-graph): mirror the shell loader read order and doc defines); 1d5c4c8b (test(migrate): the v0.85.0 refusal and the plain runtime leaves no anchor step); ec68a575 (test(docs): pin the multi count edges the shell cannot answer); 08cd5fe8 (test(migrate): the migrate and lookup cases run on both rows); 4088223d (feat(migrate): the Windows workspace migration); 304caf07 (feat(ast-doc-graph): answer the seven graph queries); 7fecd772 (merge: the phase C review's fixes into the docs phase D branch); e49ed293 (test(docs): pin the multi-doc audit and zero-hit paths); 67032f40 (fix(docs): align the single-doc writes' parity edges); 4dbe6ea5 (feat(docs): port the multi-doc writes and the removal); c92e7011 (test(init): size the stage case by the host anchor suffix); 9c7bc376 (test(windows): name the denied-write probe as the storage audit s open); 2a08c17f (fix(ast-doc-graph): gate the load cli test helper to unix); 34d08e4b (feat(docs): port the edit engine and the single-doc writes); ded7e9a8 (feat(ast-doc-graph): load the graph with the derived edges); e2275bbb (test(windows): deny the probe folder to every token); 0f7ce858 (test(windows): read a junction by its reparse attribute and deny the probe folder); 18379b66 (test(governance): class the landing settle and the bounded cleanup writes); 19c2c718 (fix(ast-doc-graph): read the oracle ECMAScript whitespace set); e28c8b00 (test(init): move the initialization cases onto both Windows rows); 66f6d4c0 (feat(init): run ctx init on Windows and settle a killed landing); e7bfa4e9 (fix(ast-doc-graph): strip a pitfall prefix like the oracle regex); 4b501bfb (fix(ast-doc-graph): discover the docs module through the drawer); 0f843aa0 (fix(ast-doc-graph): read the docs folder whole in the walk); 8a8039f3 (fix(docs): keep the read wrappers' and field edges' answers the shell's); bcd589ff (fix(ast-doc-graph): read Unicode whitespace in the evidence splits); 44eea962 (fix(ast-doc-graph): satisfy clippy and the Windows test imports); c6567386 (feat(ast-doc-graph): read the docs corpus through the read verb); 8742d6d6 (feat(ast-doc-graph): port the docs extractor and its parity corpus); c7deae30 (test(anchor): the folder link at the anchor is refused by the re-point guard); b93b136c (feat(docs): port the read verbs to the Rust docs program); 233f8c3f (docs(ast-doc-graph): correct the corpus regeneration command); 708f8cad (fix(ast-doc-graph): count the compiler API line breaks); cbfc12f2 (fix(ast-doc-graph): keep the oracle computed key text); 0945f6a8 (fix(ast-doc-graph): keep an explicit this parameter in signatures); 4631c018 (fix(windows): harden the anchor shape, the device grammar and the config decode); 23e9a670 (test(ast-doc-graph): cover a JSDoc before a plain leading comment); ca098e4c (feat(ast-doc-graph): keep the index non-fatal on a syntax error); 2dbcbf2f (feat(ast-doc-graph): port the extractor edge-case rules); b7934922 (test(docs): prove the audit verb under an aliased install); 7014a9de (fix(docs): harden the audit port's parity and bind the crate to the adopted lints); 3eeb7749 (test(storage): the Windows write test asks the ACL, and the census rows follow the anchor); 0dd13c52 (fix(ast-doc-graph): refuse a store write that carries another format); 32e93a18 (fix(ast-doc-graph): compare repeated rows by occurrence and check the store format first); ce0a3b89 (chore(ast-doc-graph): ignore the crate's cargo build output); 7feacdd8 (test(windows): the grammar, reparse, writable and long path cases run on the hosted rows); 3355f3f7 (feat(engine): the Windows foundations of init and migrate); f3d97943 (test(real-catalog): drop the retired awk need from the metadata table); ed8586a4 (test(ere-awk): read the shipped filter rules, not the retired awk programs); 0e006b4d (docs(toolchain-filters): correct the adoption path and the stale claims); d8563c48 (fix(extension-check): read a host binary line as an installed program); f76aa2fd (test(ast-doc-graph): add the 61-file reference corpus and the exact comparator); 5bd03e16 (feat(ast-doc-graph): add the Rust graph workspace and the JSON store); bf5f87ab (feat(docs): port the audit verb to the Rust docs program); e3d084e0 (feat(storage): one path spelling, refused drive-relative and device shapes, a real writable test); 3988fe1f (ci(windows): split the suite into two shards per triple); 7203638e (feat(toolchain-filters): one Rust binary for the five filters); 1dcd1152 (chore(workspace): add the LF block and the history-walk line); and the release commit.

## [0.91.0] - 2026-12-07

MINOR: Windows joins the native core's shipped platforms. Both Windows assets carry `ctx.exe` at every placed path, `install.ps1` installs it with its checksum onto the PATH, and the hosted Windows vitest leg runs the native core's 14 projects after `cargo test` and before the archive smoke, in four steps whose every project runs one test per file at a time. The load gets lighter: a finished task renders as its one line, only the three most recently finished tasks keep their completion receipts whole, a finding another finding supersedes leaves the load, and every page fills to 500 lines or 40,960 bytes. The core law gains `read-whole`, the unit laws restate what a closer may lean on, and the four record rules the corpus carries are reconciled to the shipped load. The release also documents every cross-crate public item, closes the drawer's seven entry points on one absolute runtime anchor, fixes the catalog pick's Windows long-path failure and the cached list's git dependency, and trues the Windows refusal texts. It adds no record field, shape, configuration key, or command, and removes none: the base payload's law texts, the load's rendering, the docs and the Windows fixes are MINOR by the version rule, so this section carries no Breaking item.

The limits: the shipped shell extensions (the docs plugin, the code graph, the git module, and the toolchain filters) are out of scope on Windows, not ported, tested, or promised there; a host with Git for Windows may meet their declared needs, but the release does not cover it, while the extension protocol and a driver extension install stay in scope. `ctx init` and `ctx migrate` on Windows are the Windows workspace follow-up after v0.91.0, so a new Windows workspace waits for that follow-up, and the shipped refusal texts name it rather than a version. Both Windows assets are hosted tested by their cargo test and the 12-step machine smoke, and unverified on a real machine; the native core's 14 projects also run on the hosted Windows vitest leg, which informs and never gates the upload. macOS arm64 is verified by the gate, and the other unix builds are built and unverified.

The upgrade path from v0.90.1: install the new machine ctx with `install.sh`, or `install.ps1` on Windows, then apply the tag's payload tree to the drawer, copying `base/AGENTS.md` and `base/.contexture/` from the tag's tree (`git archive <tag> base/`, or a checkout that was never built), never from the platform archive or a built checkout, since both carry the binary at the seven placed paths a machine drawer keeps as links; the core law source and the unit module's laws changed, and no `ctx migrate` step reseeds a format 1 drawer. Then run `ctx compose`. A v0.90.1 drawer needs no record or command change; `ctx migrate --dry-run` plans only the `record-format` step that stamps `record.written-by` to v0.91.0, and `ctx migrate` lands it. Move the official catalog pin with `ctx extension catalog add official ahmetegesel/contexture/extensions@v0.91.0`, then `ctx extension catalog update official`; reinstall the shipped extensions by name only if a version moved, and none did (docs-discipline 1.13.1, ast-doc-graph 1.6.5, git 1.1.2, starter-rhythms 1.1.2, toolchain-filters 1.1.2). A Windows workspace still waits for the `ctx init` and `ctx migrate` follow-up.

### Added

- The Windows assets ship the native core: `contexture-x86_64-pc-windows-msvc` and `contexture-aarch64-pc-windows-msvc` carry `ctx.exe` at every placed path, beside the bare `contexture-<triple>.exe` assets, each built by the tag's workflow and hosted tested by its cargo test and 12-step machine smoke. The host still needs nothing beyond the download for the binary; Git for Windows is no longer needed by the installer.
- `install.ps1`, the Windows twin of `install.sh`: `irm https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.ps1 | iex` fetches the platform's `contexture-<triple>.exe` and `SHA256SUMS` from the release or a `-From` folder, checks the sum with `Get-FileHash`, places `ctx.exe` in the bin dir (`-BinDir`, the user's `~/.local/bin` by default), writes the user PATH, and forwards `-NonInteractive`, `-Extensions`, `-Dir` and `-DryRun` to `ctx init`. The machine-architecture pick reads the native environment's `PROCESSOR_ARCHITECTURE`, then the process's `PROCESSOR_ARCHITEW6432`, then .NET's `OSArchitecture`, so an x64-emulated PowerShell on an arm64 machine installs the arm64 asset.
- The Windows vitest leg in the test workflow: on every push to `main` or `unit/portable-runtime` and on every pull request, the Windows job installs, builds and places `ctx.exe`, then runs the native core's 14 projects in four steps (unit-verbs, the rest of group A, unit-record, the rest of group B) at 120, 60, 120 and 120 minutes inside a 480-minute job, every POSIX-only case skipped by name with its reason, and the archive and machine smoke after them. Every Windows project runs one test per file at a time, with the Windows child bound at 180 s and the hook bound at 240 s.
- The drawer's one runtime anchor: `.contexture/runtime` is the one absolute link to the machine binary, and the seven storage and data paths are links relative to it (`../../runtime` from `.contexture/storage/scripts`, `../../../runtime` from the posix driver folder and the unit data program). `ctx init` writes the shape, `ctx migrate` gains a unix-gated runtime-anchor step that normalizes an absolute-link layout while `record.format` stays 1 and leaves a copied runtime alone, moving the binary re-points one link, and `.contexture/runtime` is ignored by git.
- The release gate's doc command (`RUSTDOCFLAGS=-D warnings cargo doc --no-deps --locked`) joins the ship's staged gate, so a broken doc link fails before a tag.

### Changed

- The load: a finished task with no head text and a one-line objective renders as its two-space `[DONE] <slug>: <objective>` line with one `ctx unit task show` footer; the three most recently finished tasks keep their completion receipts whole and every other live receipt renders as its one line; a finding another finding's `SUPERSEDES` names leaves the knowledge section with one `ctx unit finding show` footer; a page fills to 500 lines or 40,960 bytes, ending only before a block that would pass it, so a section may span pages and one oversized block takes its own; and a second objective rewording closes every earlier live rewording receipt. The four record rules carry the shipped texts (`the-record-r8`, `the-record-r-agqjp`, `the-record-r-njns2`, `the-record-r-objv1`), and the board's rhythm-in-force line is stated where it reads.
- The core law's `read-whole`, after `load-only-needed`: an artifact is read whole unless its content is already known and a specific part is needed for a reason you are sure of, a partial view of an unread artifact is blindness, a named section or bounded lookup is the whole of that target, and `load-only-needed` chooses which artifacts, never how much of a chosen one. The boot's every-page load and the dispatcher's whole report read are the same rule.
- The unit laws' closer clause: a closer may not lean on a completion receipt or a task for its baseline, since the load carries a receipt whole only for the three most recently finished tasks and a finished task as its objective line; a done closer carries the outcome and the evidence that matter itself.
- Every cross-crate public item is documented: 43 declarations and 24 public fields another crate names carry their doc lines, the off-unix `entry::record` twin among them, 95 rustdoc warnings close, and 0 cross-crate item reads undocumented. The internals stay to their module and crate headers.
- The catalog's Windows long-path failure is fixed: the picked folder is materialized with a private index (`git read-tree <commit>:<folder>`) and `checkout-index` into a short stage, then renamed into its cache key, so no worktree metadata is written under the deep clone; a picked folder behind the Windows 260-character limit no longer refuses, and the clone, catalog, checkout and pick refusals carry git's first stderr line. The list cache records the commit each ref fetch resolved at `lists/<source sha>/refs/<sha256(reference)>`, and a cached `ctx extension info` answers it with plain files before any git runs, so a blank `GIT_CONFIG_GLOBAL` cannot read a fetched list as absent; a pin is its own answer.
- The shipped Windows refusal texts name the follow-up after v0.91.0 instead of promising v0.91.0 from inside v0.91.0, and a governance pin forbids the promise class at any version.
- The release carries the 13 platform files: six archives, six bare binaries and `SHA256SUMS`; both Windows assets are hosted tested and unverified on a real machine, macOS arm64 is verified by the gate, and the other unix builds are built and unverified. The Windows suite's wall is the cost of the all-serial pool on the x64 runner, named in the test guide; the parallel Windows-suite work belongs to the next release.
- Version 0.91.0 at `base/Cargo.toml`, the four `base/Cargo.lock` packages, the loader and the core law source; the base-only golden is recomposed on the staged base, and the official catalog default resolves at `v0.91.0`, whose tag carries `extensions/catalog`.

### Fixed

- The docs-discipline load-end nudge case expects the paged load's rule (no nudge on any page before the last, the nudge after load complete on the last, behind the conventions line), with a 3-page case that proves it, where the one-page fixture made the earlier-pages check empty.
- `ctx run` and the engine read an archive through tar's own folder, so an absolute drive-rooted path (`D:/...`) is a local path and not a remote host.
- The drive-root drawer reads and writes on Windows: the freeze enters the drawer root with one separator and before the root stop, the drawer read keeps the drive colon, the driver identity compares across workspace spellings, and the mover's core calls read a real empty file instead of a device.
- A ref token's bytes stay whole on Windows: `os_bytes` uppercases only a drive-rooted `x:/` shape, so `a:b#x` keeps its bytes and the refs-to diagnostic is exact.
- The unit data program resolves through the placed name on Windows (`data.exe`), so the unit search and the migrate sweep answer where they refused with `ERR_DRIVER_NOT_FOUND` or an empty answer.
- `install.ps1` accepts the documented `-BinDir`, `-NonInteractive` and `-DryRun` flags, compares the CRLF-stripped PATH entry, cleans a failed `SHA256SUMS` stage, and proves the URL-path bad-sum refusal.
- The Windows suite's test-only fixes that the hosted rows drove: the shared path key normalizer and its `fileKey`/`hostPath` inverse, the census line numbers across a drive colon, the dead lock holder's host pid, the POSIX-only skip helper and its census plants, the sandboxed child cache and temp names, the search timeout case's native pids, and the fixture's own git reads with long paths.

Commits in the range: 0972714b (merge: the all-serial Windows suite into the release branch); 8465eb7b (test(windows): serialize every project's in-file pool and widen the step bounds); a065fcc0 (merge: the drawer runtime anchor into the release branch); 1cc9f5cd (test(docs-discipline): prove the load-end nudge on a multi-page load); 06e7898e (test(unit-verbs): serialize the Windows project's concurrent tests); f9933921 (docs(migrate): scope the RuntimeAnchor plan to links that still resolve); f0d3f94c (docs(adoption): the anchor's one re-point and its ignore line); dc4d06e9 (fix(migrate): name the runtime anchor's one re-point when it names no binary); d65b9664 (merge: the Windows refusal text into the Windows branch); ef46aaf4 (docs(ci): true the two stale Windows comments in the test workflow); 86466cdb (test(docs-discipline): expect the load-end nudge on a one-page load); 111c86c8 (review(wintext): name the follow-up in the shipped words and widen the pin); 17c2133b (merge: moved-step warnings into the release branch); 7a685399 (fix(engine): compile the runtime anchor on Windows); 258c5853 (fix(windows): state the workspace follow-up in the refusal strings); 215bed39 (test(unit-record): correct the Windows timeout counts); 8690ad86 (merge: release six guides into the release branch); 29ffe515 (test(unit-verbs): pin the data-program deprecated-root warning); 407f5ffb (review(release-six): quote the released migrate warnings and the Windows pool); 22b6e898 (fix(migrate): normalize only a link layout, never a copied runtime); 5483bc4e (review(release-six): correct the guides' Windows claims); 7651ceca (test(unit-record): serialize the Windows project's concurrent tests); 4a5e7458 (merge: cross-crate docs into release six); aa62b265 (docs(record): document the store notice field); 34baedac (docs: document the cross-crate public fields); 3db1b56d (fix(unit): name ctx migrate in the moved-step warnings); 4db66f00 (docs(release-six): reconcile the guides to the Windows release); bbb88f6e (docs(storage): document the off-unix entry record twin); 5381c826 (docs: name the drawer runtime anchor in the guides); 3ac13589 (feat(init,migrate): anchor the drawer runtime at .contexture/runtime); d267c36f (docs(tests): make the doc gate live in the test guide); db3d7800 (docs(record): document the cross-crate carriers and close the rustdoc warnings); 47b56228 (docs(engine): document the cross-crate entry and close the rustdoc warnings); db0c84a3 (docs(storage): document the cross-crate surface and close the rustdoc warnings); 264be6c7 (feat(unit): carry a done closer's own outcome and evidence); 8e895fc2 (Merge unit/lighter-load-rules into unit/release-six); aa12e3f9 (fix(hosted-ci): run unit-record alone on the x64 suite); 70712aa2 (fix(hosted-ci): give the x64 group B 75 minutes and the job 180); 48dec83d (test(unit-verbs): raise the verb-output hook bound for the x64 runner); 42ff793e (fix(install): read the machine architecture, not the emulated one); 24ad09b7 (fix(tests): give the Windows suite hooks 240 s); 8cabeb35 (fix(ci): give the x64 unit-verbs step 60 minutes and the job 150); a6fe0a6e (test(search): check the native pids in the timeout case on Windows); 34837da3 (fix(install): read the native architecture when PowerShell is emulated); 3c54159d (fix(governance): class the catalog ref write); 6270faa7 (test(hosted-ci): run the x64 suite as three groups); 6bc8f817 (fix(package): resolve a cached catalog list without running git); e9e760bf (feat(laws): read the whole); 0734b5be (fix(package): materialize the picked folder without a worktree); 6581076f (test(hosted-ci): run the Windows suite as two 45-minute groups); f707341b (test(posix-audit): give the fixture's own git reads long paths); 341639d5 (test(engine): pin the archive path split before tar reads it); b5b2493f (test(posix-audit): give the sandbox git long paths and the file transport); c0deb4d0 (test(posix-audit): return the refusing-probe nudge case to its marked file); 94255d06 (fix(engine): read and extract archives through tar's own folder); 20f34689 (fix(install): accept the documented PowerShell flags and the CRLF proof); 4318c31c (feat(install): add the Windows PowerShell installer and its hosted proof); 6fcbfacd (feat(unit): fill load pages to their budget); bfa7997d (test(posix-audit): read the sweep and leftover tree keys through the shared key); b872ca0e (fix(unit): render opaque knowledge items in the load); 0e97ac96 (test(posix-audit): read the hosted path assertions through the shared key); 64f0c432 (test(posix-audit): return the shell fixture cases to their marked files); 94873e67 (feat(unit): leave superseded findings out of the load); 8f3014a2 (test(posix-audit): cover every POSIX kind per case and read code only); 3d205a7e (feat(unit): load older completion receipts as the short line); dbe81abd (docs(test): state the marked-file rule with the widened markers); 87c760f0 (test(posix-audit): name the widened reasons in the marked files); 3564a0f5 (test(posix-audit): widen the census markers and prove the helper skips); 72697b2d (test(unit): rename the load golden stage); 7c17b624 (refactor(unit): remove the unit.receipts configuration key); 23a4f624 (test(posix-audit): place the engine split's hosted reds); df01b030 (refactor(unit): remove the whole load form); 1ec584ed (test(posix-audit): drop the imports the split left unused); 353ca356 (test(packages): keep the filter warning case in its marked file); 56b136d4 (test(store-module): split the last cross-platform declarations into native siblings); c44a183b (test(governance): split the cross-platform declarations into native siblings); 0ed8be6c (test(packages): split the cross-platform declarations into native siblings); 72d274fe (test(unit-verbs): split the cross-platform declarations into native siblings); c968176a (test(drivers): drop the dead unwritable support and name the getconf return); 0a876231 (test(drivers): return the fixture and getconf cases and read the moved paths as keys); eee1bd70 (test(engine): drop the imports the split left unused); 42b29c0b (test(engine): move the cross-platform help-from case to the native sibling); e64d0f41 (test(engine): return the SIGPIPE case to the marked search file); 77954f06 (test(engine): split the mixed engine files into native siblings); c0a2d21f (test(drivers): move two cross-platform resolver cases to the native sibling); 1ec42ce1 (test(drivers): split the storage matrix into native siblings); d2439e0a (test(storage): pin the drive-root shape os_bytes keeps honest); 9403ba22 (test(windows): skip the trailing-dot, SIGPIPE and fan-out limits by name); 6fe0a08a (test(governance): read census line numbers across a drive colon); 0ebdb77f (test(harness): take the dead holder's host pid); f554bf38 (fix(storage): keep a ref token's bytes on Windows); c8b03574 (test(windows): skip the argv byte cases by name); 58b352da (test(windows): skip the shell, awk and extension cases by name); 58ef27e8 (test(windows): select posix alone on a Windows host by default); 432591ab (test(windows): skip the fixture driver half by name); d74f4333 (test(windows): select posix alone on the Windows leg); f54d9591 (test(windows): keep a root in the key normalizer); b86fc36d (test(harness): prove the key normalizer in the env case); 6530bb22 (test(windows): compare record paths and placed names); 58baa22e (test(governance): read census keys through the normalizer); 9bcaa448 (test(windows): share one path key normalizer); 335773dd (docs: describe the whole load, the receipt rule, and the title chain); eb3bfef9 (docs(unit): show the closer line's canonical indent); 391379c8 (feat(unit): close earlier objective receipts when the objective is reworded); bb342759 (test(windows): ceiling the placed-data case at its scratch); 5478d554 (test(unit): cover the receipt anchor edges and correct the config refusal wording); cfc04f13 (fix(engine): resolve the unit data program through the placed name); 1e353d59 (feat(unit): load only the newest completion receipts whole); b494ec4d (test(unit): cover the finished-task line edges and correct the fallback wording); 97db4d15 (feat(unit): load a finished task as its one line objective); 12bbc601 (docs(test): name the Windows vitest leg in the guide and the overlay); 9f4a25c6 (ci(test): run the native core suite on the Windows rows); 53b2a8b3 (fix(unit): refuse a leading unknown load flag and refresh the help baseline); c8da4b73 (test(posix): keep the transfer lock case off the POSIX sleep shim on Windows); e7564b39 (feat(unit): add the whole load as one piece with its size and hash); e7df6dab (test(governance): key the native census lines on a Windows host); 40fc7ad0 (test(governance): key the census paths on a Windows host); 0fc2ccf7 (test(posix): drop unused split imports); 4ba4fd90 (docs(test): state the per-file POSIX rule and the live counts); c7e13e2f (test(harness): read the tree mode as the entry type on Windows); 1ff25fd4 (test(posix): split the four single-marker suites); ab8c6d55 (test(posix): clear the three false POSIX markers); f27944ed (docs(test): scope the proposed status); 67e32c68 (docs(test): add the testing standard); d97472b8 (fix(storage): enter the drive-root drawer root in the freeze); f1e2ca46 (fix(storage): read a real empty file for the mover's core calls); 3db787d8 (fix(storage): open the behavior probe on a real file and name the refusal at the test seam); b525db8a (fix(storage): compare a driver by identity across workspace spellings); 7bcbf5d5 (fix(storage): read a drive-root drawer with one separator and before the root stop); a820b752 (test(windows): give the eight non-resolver walk cases their product surfaces and a deadline); 06524212 (fix(harness): make the POSIX census and its proof Windows-safe); e00787da (test(harness): prove the POSIX-only helper skips on a mocked win32 host); 74f2ae67 (test(windows): skip the POSIX-only suites with a named reason and sandbox the child cache); 14514a0c (fix(harness): close the review findings on the Windows naming and env); 98125487 (fix(harness): drop a finished call from the sweep); b7fa323c (test(harness): kill the Windows tree and name the binary); and the release commit.

## [0.90.1] - 2026-12-05

PATCH: the Windows test, path and installer fixes that let the two Windows archives pass their rows and the machine smoke, and the 13 platform files. The v0.90.0 tag's Windows rows stopped at `cargo test`: the `windows_minimum` fixtures still built the old in-drawer shape (a `.contexture/ctx` and no configuration), so under the machine lookup every case answered `no drawer found`, and both Windows archives were absent from the Release, which named the failed run. The fixture fix is test-only; the other two correct the ceiling's drive-prefix split and the installer's platform pick, and neither changes behavior on a unix host or on a Windows shell that reports its machine correctly. The upgrade path is no hand step: the platform's archive, or the usual update; the two Windows assets return, each hosted tested by its cargo test and the 12-step machine smoke, macOS arm64 is verified by the gate, and the other three are built by the tag's workflow and unverified.

### Fixed

- The `windows_minimum` fixtures build the machine drawer (a configuration with `record.format: 1` and the unit data tool placed), so all 26 cases run under the lookup and both Windows rows pass at `8681ac1b`; the batch recovery, storage, engine and record targets passed unchanged.
- The storage drawer's ceiling keeps a Windows drive prefix whole (`C:` is not split as a list separator) and compares each ceiling entry and the walked folder after resolving both, so a drive-rooted `CTX_CEILING_DIRECTORIES` stops the walk at its ceiling; unix behavior is unchanged (`45d0d69e`).
- `install.sh` honors `CTX_PLATFORM` before its `uname` pick, exact-matched against the six shipped triples, and refuses an unsupported value by name before any write; the machine smoke hands the bare asset's own triple to its install, so an arm64 Windows runner whose Git Bash is x64 installs the asset it was given, while the x86_64, unix and host paths keep their pick (`570e0e21`).

### Changed

- The release carries the 13 platform files: the six archives, the six bare binaries and `SHA256SUMS`; the two Windows assets return, each hosted tested by its cargo test and the 12-step machine smoke, macOS arm64 verified by the gate, the other three built and unverified. No record field, configuration key, command or output changed.

Commits in the range: 8681ac1b (test(windows): build the machine drawer in the windows_minimum fixtures); 45d0d69e (fix(storage): stop the drawer walk past a drive-prefixed ceiling); 570e0e21 (fix(install): honor CTX_PLATFORM in the machine pick); and the release commit.

## [0.90.0] - 2026-12-05

MINOR: ctx is installed once per machine on the PATH, and a workspace is set up by `ctx init`. `install.sh` places the platform's `contexture-<triple>` asset with its `SHA256SUMS` checked, and `ctx init` writes a fresh workspace: the loader saying `ctx compose`, `record.format: 1`, the official catalog at the binary's tag, the LF block, and the chosen extensions, with the seven storage and data paths as links to the running binary and no engine entry. `ctx` finds its drawer by lookup from the working folder, stopped by `CTX_CEILING_DIRECTORIES`; `ctx migrate` moves a pre-v0.90.0 drawer to the machine shape at its format 0 step, with the scoped backup, the storage freeze, the last-stamped-step resume, and the extension data-format upgrade hooks. The catalog selection reads only a catalog's list from a shallow blobless clone and the picked extension's tree at the exact commit. The Rust toolchain is pinned at 1.93 with the Windows target check in the release gate, and the release's refactor share (P2 and the install and root work) holds the no behavior change cleanups named below.

The upgrade path from v0.89.1 is the update in `docs/adoption.md`, Updating: install the machine ctx first (`install.sh`, or the bare `contexture-<triple>` asset and `SHA256SUMS`) and read `ctx --version`; from the workspace root run `ctx migrate --dry-run`, then `ctx migrate` on the human's go; move the official catalog pin to the release and reinstall each shipped extension by name; verify with `ctx compose --check`, a boot, `ctx unit audit`, and the ground check; then commit once as a team, each teammate installing the machine ctx first. A workspace whose harness permission rules name `.contexture/ctx run` rewrites them to `ctx run`. A drawer older than the v0.89 line is refused, naming its release's Updating guide. The archive is the manual extraction artifact, never the update path.

The release is MINOR by the version rule: it adds the machine install, the migration, and the catalog split, and removes no record field, shape, configuration key, or command a workspace reads. Its breaks are the runtime's form, the command path, and three installer and migration retirements, each with the adopter step below.

### Breaking

- `ctx` is installed once per machine on the PATH: `.contexture/ctx` becomes `ctx` in the loader, the laws, the rhythms, the help, `ONBOARDING.md`, the guides, the extension READMEs and scripts, and an adopter's harness permission rules. A harness rule that names `.contexture/ctx run` must name `ctx run`, since a machine drawer carries no engine entry to answer there. Adopter step: rewrite each `.contexture/ctx` command and permission rule to `ctx`.
- A machine drawer carries no engine entry: its seven storage and data paths under `.contexture/` are links to the running binary, and a checkout's placements are the tests' own. A drawer tracked in git untracks those paths, since a link or a binary serves one machine. Adopter step: untrack the placed paths and let each member install the machine ctx; the migration makes the seven links.
- A drawer built before v0.90.0 is format 0: it carries a runtime copy at the drawer's engine entry, or `record.format: 0`, and refuses every public verb until `ctx migrate` moves it; a drawer newer than the binary refuses naming its version and `record.written-by`. Adopter step: install the v0.90.0 ctx first, then run `ctx migrate`. A v0.90.0 `ctx.exe` does not migrate a Windows drawer until v0.91.0, and v0.89.1 remains the Windows setup path.
- `install.sh` is the machine installer: `--tag` retires, the old source-tree and archive `--from` install into a drawer retires, and the platform archive becomes the manual extraction artifact for a pinned tag or inspection. Adopter step: a fresh workspace installs the machine ctx and runs `ctx init`; a pinned tag is reached through that tag's own Updating guide.
- A workspace module whose script sources `config-lib` for `config_owner_verb` refuses the migration plan until it declares `# config: owner` or is disabled by name. Adopter step: keep the schema, declare the line, and delete the script verb.
- A module whose manifest raises its `# data-format:` runs its `# hook: upgrade` in `ctx migrate` after the namespace backup, under its own tag; a lower number refuses at plan, and a rise with no hook refuses. Adopter step: declare the upgrade hook.
- `ctx unit migrate` keeps only `--sweep`: the root move and the pointer rewrite move to `ctx migrate`, and `--forward` retires. Adopter step: run `ctx migrate` for the moved steps; a v0.85.0 drawer uses that release's verb.

### Added

- The machine installer and `ctx init`: the bare `contexture-<triple>` asset from `releases/latest/download` or `--from`, `SHA256SUMS` read on stdin, `--bin-dir`, the six triples, and the old workspace flags forwarded to `ctx init`; `ctx init` writes the staged workspace (the loader saying `ctx compose`, the core law source, the four builtin module folders, the seven links, `record.format: 1`, the official catalog at the binary's tag, the ONBOARDING, the LF block once, the compose, and the extension menu with the install on the human's go), refuses inside an enclosing drawer, names a shell-era drawer's migration, and leaves no half workspace on a failure.
- The shared drawer lookup and the format gate: the nearest `.contexture` holding the configuration from the logical working folder, the inclusive `CTX_CEILING_DIRECTORIES`, an inherited `CTX_ROOT` ignored, `CTX_DIR` equal to the walked drawer, the drawer's parent as the root, `engine_bin` as `CTX_BIN` or the running binary, and a config-less `.contexture` skipped; the format gate (absent or 1 current, 0 or an engine entry served to `ctx migrate` alone, a number above 1 refused) and the no-drawer verbs (`--version`, `init`, `help`, bare `ctx`, `help --all`, and `run` answer; every other public verb and the private entries refuse one line naming the working folder, the ceiling, and `ctx init`).
- `ctx migrate`: the plan with `--dry-run` (no lock, no write), the scoped backup, the storage freeze, the last-stamped-step resume, the native root move and pointer rewrite, the workspace module refusal, the extension `# data-format:` and `# hook: upgrade` lines with a per-namespace backup, and the format 0 step (the v0.89 line acceptance from the loader's and the core law source's headers, an older drawer refused naming its release's guide, the runtime copies backed up and removed with the payload reseeded, `package.<name>` lines rewritten to `extension.<name>`, the shipped sources refreshed to the official catalog at the drawer's tag, the extensions reinstalled with data kept and unmet needs named, the loaders to `ctx compose`, the LF block once, `record.format: 1` and `record.written-by`, and the recompose), with the Windows refusal naming v0.91.0.
- The catalog split: the selection side reads only a catalog's list from a shallow blobless no-checkout clone at the ref or exact pin, capped at 1 MiB; `ctx extension info` fetches only the picked manifest and refuses a probe; the install sparse-checks-out only the picked folder at the exact list commit, counts its files from the tree, refuses over 10,000 naming the count and the entry, and prints the preview's fetch and archive lines; the cache keys split into the list, the shared clone, and the picked tree.
- The 1.93 toolchain pin with `rustfmt`, `clippy`, and the Windows target, both workflows installing and defaulting it, the Windows target check in the release gate (G10) and the ship breath, and the workflows census.
- The machine smoke as the release smoke: install, `--version`, `ctx init`, the compose, a unit's life, an extension, and a record, with its install and audit plants.
- The refactor share: zero production unwraps and panics in all four crates, one refusal carrier per crate boundary with `Display` and `std::error::Error`, `# Errors` on the public `Result` surfaces, the seven panic lints at deny with the test allowances, and the pinned lint table.

### Changed

- The five extensions at docs-discipline 1.13.1, ast-doc-graph 1.6.5, git 1.1.2, starter-rhythms 1.1.2, and toolchain-filters 1.1.2 (only docs-discipline and ast-doc-graph move at this release); the extension scripts resolve `CTX_BIN` or `ctx` on the PATH, and a PATH without ctx refuses rc 2 naming the need.
- The release workflow publishes each platform's archive, its bare binary, and `SHA256SUMS` (13 files), and `install.sh` reads the bare asset; the official catalog default moves to `v0.90.0` with the tag; the corpus and the guides are reconciled to the machine shape (the lookup, `ctx init`, `ctx migrate`, the seven links, and no engine entry).
- The engine's dispatch, help, hooks, run, and storage answer from one binary on the PATH, and the extension scripts and the shipped text name `ctx`; the behavior suite pins the bytes.
- The release gate runs the cargo half before the behavior suite, and the docs check over this release's delta reads CLEAN (PROCESS-OWNED).

### Fixed

- `ctx migrate` prints the team renormalize command on a resumed run after the format 0 step (19e79b39), and the four installer-only guide truths and the `CTX_RELEASE_ASSETS` refusal are corrected (483566b5).
- The catalog truth fixes: the archive length behind a redirect, the literal picked path, and the search and info notes (the catalog reviews).
- The record format and written-by read on a resumed migration, and the plan's format answer (19e79b39).
- The docs the release's reviews found false: the engine guide's machine section, the operations and system-map rows, the conventions line and ship breath, the docs-module and extensions version strings, and the five guide truths (review-install-d 1 to 7; review-migrate-d-2 1 to 3).

### Removed

- The in-drawer runtime copies and the archive update path: `ctx migrate` backs the copies up and removes them, and the archive is the manual extraction artifact.
- The `.contexture/ctx` literal from the shipped text and the scripts, 279 occurrences in 20 files, with the machine-text census holding the rule.
- The old installer's tag chain and archive install into a drawer, `--tag`, and the archive `--from`.
- `ctx unit migrate`'s root move and pointer rewrite and its `--forward` parser; `--sweep` alone stays.

Commits in the range: c9903108 (chore(rust): pin the toolchain at 1.93 with the Windows target); f841a5dd (test(governance): pin the toolchain and the workflow channels); 68d99353 (docs: name the Windows target check in the gate and the ship breath); 4b9a7b95 (fix(governance): whitelist the toolchain pin and true the gate counts); 340940dd (feat(extensions): read a catalog list from a shallow blobless clone, keyed by source and commit, capped at 1 MiB); 180958a4 (test(governance): class the catalog metadata fetch writes); 8fe6b1e8 (fix(extensions): fetch the info tree, refresh an unpinned catalog, keep the pinned clone apart); c6d90d8a (feat(extensions): pick only the selected folder and read info's manifest alone); a08d08c7 (fix(extensions): read the archive and picked path the way the source states); e6558741 (docs(extensions): state the catalog list and picked-tree split); f395bc5d (docs(extensions): correct the catalog split's no-file, clone and preview truths); 5f3be1de (refactor(storage): fold refusals into one carrier with Display and Error); 7597f81a (test(storage): pin the refusal carrier's non-UTF-8 bytes and relayed code); 3c16677b (refactor(record): fold the error shapes into one refusal carrier); 0999c9bf (refactor(record): remove the production unwrap sites); 3e887702 (docs(record): add the errors sections to the public results); dc9f85c6 (refactor(engine): fold the error shapes into one carrier with Display and Error); 139422ab (test(engine): pin the carrier display and correct the errors docs); a1a389ba (test(ctx): pin the binary's unnamed-entry refusal and exit code); c789f213 (lint(clippy): deny the seven panic lints, test code excepted); 2bc0108e (test(ctx): mark the Windows integration tests cfg(test) and refresh the gate counts); 787a7fe8 (feat(install): place the release bare ctx binary on the PATH); a8ad489b (docs(install): the machine installer and ctx init in the guides); 663c2671 (fix(install): check the source before writing and restore the lost proofs); 95aa41fb (test(install): restore the unreadable-asset checksum refusal); 4e80eaf5 (feat(init): add the machine workspace initializer); 6d29e1e6 (test(base): cover ctx init's workspace, guards, flags, and LF block); cf743c3e (test(init): pin the CRLF whole block and the separator before an appended block); 98b633dd (fix(init): read the config before the runtime markers and harden the guards); 0f540151 (feat(storage): one shared drawer lookup and the CTX_DIR check); 845c202c (feat(engine): the drawer lookup gate, no-drawer verbs, and engine_bin); 1bc4199d (test(harness): run the built binary from a machine drawer and pin the lookup matrix); 31f9c669 (docs(review): correct the drawer root, the migrate stub and the resolver env truths); 556d921e (docs(install): sweep the shipped text to the ctx name); 51924339 (feat(install): name ctx in the shipped strings and scripts); 56868015 (test(governance): census the shipped machine text); 69942c00 (style(engine): trim the payload module's trailing blank lines); f17c20f0 (fix(install): restore the test guide's dev placement and adoption truths); d5695510 (docs(install): the machine install in the guides, onboarding and censuses); 3eed841c (test(install): the machine release smoke and the machine-shape helpers); e8781653 (test(ci): the test workflow's smoke caller passes the bare asset); 4848b7aa (docs(install): the format 0 and no-drawer answers read apart); a1b803cd (docs(install): the review's archive, link and test-guide truths); 1818770d (feat(migrate): the workspace format migration's plan, freeze, backup and resume); e36d9f17 (test(migrate): the plan, backup, freeze, resume and refusal cases); ced4eb95 (fix(migrate): refuse a record read the plan cannot complete); 07ebe4b6 (fix(migrate): print the storage freeze the run takes); 8ca792bb (refactor(unit): keep ctx unit migrate's sweep, naming ctx migrate for the moved steps); d77459ea (test(engine): refresh the unit help rows the migration moved); f252b980 (fix(migrate): refuse both roots before any move and keep the dry run read-only); 16f4fcd8 (feat(migrate): the format 0 shell-era step); 7be687cb (test(engine): the v0.89.1 shell-era migration cases); 24e30fdd (test(governance): the shell-era machine text rows); a0e59e6f (fix(migrate): share the LF block and the payload links, and compile on Windows); 7f0def92 (fix(migrate): leave a driver extension installed through the format 0 step); 15e22599 (fix(migrate): harden the format 0 catalog, record and resume reads); a6ba365b (feat(migrate): run extension upgrade hooks on a raised data format); f3d6fc08 (test(governance): pin the migrate record write census rows after fmt); 94fb357c (fix(migrate): fail loud on unreadable extension data formats); 76bae392 (feat(migrate): refuse unported workspace modules in the format 0 plan); f6f20646 (docs(adoption): rewrite Updating to the machine migration); 25b1c9bb (test(migrate): name the release fixture beside its tag twin); caf47c35 (test(migrate): take the release asset folder from CTX_RELEASE_ASSETS); 483566b5 (test(migrate): print the team renormalize, correct the installer guides, refuse a bad assets folder); 19e79b39 (fix(migrate): print the team command when a run resumes after format 0); 61a01e63 (docs(the-engine): state the machine install, the lookup, ctx init and ctx migrate); and the release commit.

## [0.89.1] - 2026-12-04

PATCH: the lint fixes that let the Windows archives build again, and the six platform assets. The release workflow's two Windows rows stopped before any test on three lints in Windows-only code the macOS gate never compiles; the hosted test workflow then met two Rust 1.100 clippy lints in `ctx-storage`, and the runs after them three more in `ctx-engine`, a byte-string lint in a test target, and five Windows-only adopted-lint sites in the unsafe calls. Every fix is a rewrite with identical behavior: a typed pointer in place of a cast chain, the prelude `size_of`, the imports narrowed to the unix arm, `?` in place of an else arm, a cached sort key, the same one-byte array, and one unsafe block with its SAFETY comment per Windows call. No allow attribute was added, no public surface changed, and no record shape, configuration key, or command moved. The upgrade path is no hand step: the archive for the platform, or the usual update.

### Fixed

- The Windows-only code passes the adopted lint set: the job object settings take a typed `*const JOBOBJECT_EXTENDED_LIMIT_INFORMATION` and the prelude `size_of`, and the package reader gates its three unix-only helpers to `cfg(unix)`; both Windows rows compile.
- The Rust 1.100 clippy sites: `resolver/gate.rs` reads `value_b64` through `?`, `store_data.rs` and `compose.rs` sort by a cached key, `ere.rs` builds its one-byte set from the same byte, `unit_verbs/refs_wire.rs` returns early through `?`, and the `ere_awk` test target names its alphabet as a byte string.
- The Windows-only adopted lints: every Windows unsafe call in `storage/src/sys.rs` and `engine/src/children.rs` is its own block with its own SAFETY comment, keeping the same handles, order, and early returns, and the duplicated stdin handle stays open on success.

### Changed

- The release carries the six platform archives: `contexture-aarch64-apple-darwin`, `contexture-x86_64-apple-darwin`, `contexture-x86_64-unknown-linux-musl`, `contexture-aarch64-unknown-linux-musl`, `contexture-x86_64-pc-windows-msvc`, and `contexture-aarch64-pc-windows-msvc`, with `SHA256SUMS`. The two Windows assets return, each hosted tested by its cargo test and 12-step archive smoke and unverified on a real machine; macOS arm64 is verified by the gate, and the other three are built by the tag's workflow and unverified. The tag's tree carries `extensions/catalog`, so the official catalog default at `v0.89.1` resolves.

Commits in the range: d2284e53 (fix(engine): pass the Windows-only code under the adopted lints); a18ef2cd (fix(storage): pass the Rust 1.100 clippy lints); c7007e35 (fix(engine): pass the remaining Rust 1.100 clippy lints); 59021641 (fix(ctx): write the ere alphabet as a byte string); c320302b (fix(windows): pass the adopted lints in the Windows-only code); and the release commit.

## [0.89.0] - 2026-12-03

MINOR: the installable unit is now an extension and the repository's catalog is `extensions/`; `ctx package` is retired and the configuration key and hook names follow.

Our own extensions reach their data through the private `ctx _data` doorway, the internal shell library is deleted, and extensions now come from catalogs, git, archives and folders with per-machine cache and per-workspace pins; extensions can own containers, and the authoring kit (guide, new, check, rhythm) ships.

The release's refactor share (P1, B, D, R, X, C) lands in the same release, with the user-facing fixes below and the internal cleanups named.

The upgrade path from v0.88.0 is the update in `docs/adoption.md`, Updating past the extension rename (v0.89.0): rewrite each `package.<name>` line to `extension.<name>` by hand (release five's `ctx migrate` rewrites them), change `ctx package` commands to `ctx extension`, move a workspace module that sourced the deleted library to `ctx _data`, refresh the in-drawer catalog folder to `.contexture/catalog/` and the installer flag to `--extensions`, and reinstall the five extensions and the ideas and store modules at their release-four versions.

### Breaking

- `ctx package` is retired in favor of `ctx extension` (install, uninstall, list, catalog, info, update, search, guide, new, check); a call refuses rc 1 naming `ctx extension`; `package.<name>` configuration lines become `extension.<name>` and a leftover refuses naming `ctx migrate`; the hand edit is in the adoption guide.
- The repository catalog moves from `plugins/` to `extensions/`; the in-drawer catalog moves from `.contexture/plugins/` to `.contexture/catalog/` (the engine still reads the old folder through the transition); the installer flag is `--extensions` with `--plugins` as the old alias; the catalog JSON key becomes `extensions` and the config schema origin field becomes `extension`; a pre-v0.89.0 source tree or `--from` is refused, naming that release's own installer.
- The documented hook variables `CTX_PACKAGE_ROOT`, `CTX_PACKAGE_NAME` and `CTX_PACKAGE_VERSION` become `CTX_EXTENSION_ROOT`, `CTX_EXTENSION_NAME` and `CTX_EXTENSION_VERSION`; the private `CTX_PACKAGE_*` names stay; point hooks lose the extension variables.
- The internal shell library and every shell and awk file of `base/.contexture` are deleted; `json.awk`, `store-fields.awk`, `store-b64` and `store-pack` are gone; a workspace module sourcing `.contexture/storage/scripts/library` breaks and ports to `ctx _data`; the shipped extensions move (docs-discipline 1.13.0, ideas 1.2.1, ast-doc-graph 1.6.4, worked package 0.1.2).
- The 32 measured refusal rows, the core law source and law fragment parse refusals, and the package file collision rows now name the logical artifact and the fix instead of the drawer path; the labels, codes and exit tiers are unchanged; a script matching exact stderr lines updates.
- The store.cond token is added to contract 4 and the core's `locks/data/<namespace>.lock` family is retired: a driver card may declare store.cond (the read, compare and write are the driver's under its namespace lock); a card declaring it on an older core refuses ERR_DRIVER_PROTOCOL naming the token; no external driver ships before this release.
- The store module is 1.2.0: an extension may own a container, its `owner` field is kept, user writes of an owned declaration refuse, the uninstall keep/delete answer covers the container, and `ctx store check <container> --declaration=<file>` names the records a changed declaration breaks.
- The `builtin::Verb.native` field is removed (no crate outside the engine used it); the release-four refactor share is otherwise internal. The D CLI truths change exact refusals: an empty `--filter=` refuses, a malformed load page names the page form, `ctx --help extra` names the extra argument, and an unreadable workspace configuration refuses rc 2 instead of reading empty.

### Added

- Extension sources and pins: folder, https archive (optional sha256), git URL with #ref, GitHub owner/repo with subfolder and @ref, and catalog name; the per-machine cache keyed by source and exact commit/sha256 (the one write outside the workspace, sanctioned by the core law); the `pin=` and `ref=` line tokens; the install record pin; `ctx extension update` and the list drift; the declaration preview before every install and update; archive entry containment (absolute, traversal and link entries refuse); the archive update; the catalog name source and `name@catalog`.
- Catalogs: the `catalog.<name>` lines with the optional pin, the official default `ahmetegesel/contexture/extensions@v<CARGO_PKG_VERSION>` and `catalog.official: none`, the add/remove/list/update verbs, the local `.contexture/catalog` folder first, the catalog file, the no-catalog-file refusal, `ctx extension search` over every readable catalog and `ctx extension info` cache-first with `--fetch` on the human's go.
- Containers: the `# container:` manifest line and declaration file; the install owner and the ASCII-case clash with `--as=container:<name>=<alias>`; the recorded alias; the owner field and user-write refusals; the uninstall keep/delete; the update preview and `ctx store check <container> --declaration=<file>`; the store module 1.2.0. The private entries that serve it stay out of the changelog.
- The authoring kit: `ctx extension guide [<topic>]` (stance, blocks, three no-code patterns, formats, the Go bookmarks, the names, the docs pointer), `ctx extension new <name> --lang=none|sh|python|go` (four skeletons, any existing entry refused), `ctx extension check <folder>` (12 feature rows and 6 driver rows, the ten defect kinds, the live run, the driver behavior test, the cacheless scratch, the Windows name warning, the installed-name teaching), the builtin authoring rhythm (eight steps, shadowed by a workspace or extension copy), and one core law line pointing at the guide and the rhythm.
- The docs read verb (`ctx docs read`, `--hash`) and the docs extension's corpus doorway; the nudge's unit form leads with the workspace conventions line when the corpus holds workspace/conventions; the ideas module and the code graph reach their data and the corpus through the doorway.

### Changed

- The five extensions at their release-four versions (docs-discipline 1.13.0, ast-doc-graph 1.6.4, git 1.1.2, starter-rhythms 1.1.2, toolchain-filters 1.1.2), the ideas module 1.2.1, the store module 1.2.0 and the worked package 0.1.2.
- The installer stages `.contexture/catalog`, takes `--extensions` (the old `--plugins` alias), and the engine reads catalog, then the old plugins folder, then the checkout's extensions folder; the official catalog becomes valid at v0.89.0 because this tag carries `extensions/catalog`.
- The docs write pipeline uses conditioned batches with a bounded retry, no cross-call lock; the code graph reads the corpus through `ctx docs read` with hashes and `graph_meta.docs_mode`, so its docs side works under any driver.
- The refactor share: rustfmt and the 26-row lint table with the hosted gates (P1); one text definition, one long-flag reader, one refusal constructor per layer and an acyclic engine top graph (B); the five CLI truths (D); the 32 plus 13 refusal texts (R). The B public item removal and D refusals are above.

### Fixed

- `ctx compose` reads each law fragment once; a fragment that vanishes or changes in length or modified time during compose refuses rc 2 naming it instead of composing a layer missing a clause.
- The docs write race now resolves by conditions: two concurrent writers of one doc both land, two creators of one slug give one landing and one ERR_ENTITY_EXISTS.
- A conditional write on a stored key the driver cannot read refuses rc 2 ERR_STORAGE_READ instead of reading it as absent (posix and the fixture driver).
- The D CLI fixes: the package declarations read through the unified configuration grammar (both `:` and `=`), the unreadable configuration refuses rc 2 in list, catalog, info and the bare install, the empty filter, malformed page and `--help extra` refusals, and the two guide truths (the engine guide's behavior test and package declaration paragraphs).
- The container and authoring review fixes are inside the unreleased features (the aliased preview, the failed drop message, the driver container after the move, the private name refusal, the check's scratch isolation, the false install-name example, the stale payload rhythm prose) and are named by the commit-range paragraph rather than separate items.

### Removed

- `ctx package`; the `plugins/` folder name; the internal module library, `json.awk`, `store-fields.awk`, `store-b64`, `store-pack` and every shell and awk file of `base/.contexture`; the core `locks/data` lock family; the old catalog JSON key and schema field. The `plugin-versions` governance check name stays (it maps `extensions/` to `plugins/` at tags before v0.89.0 and reads `extensions/` at v0.89.0 and later).
- The v0.89.0 tag ships the six platform archives, the two Windows assets included (each only when its hosted cargo test and archive smoke pass; a failed row leaves its asset out and names the failed run; macOS arm64 verified, the rest unverified). This is the release that restores the Windows assets the v0.88.0 tag lacked.

Commits in the range: b88842ff (docs(release): carry the v0.89.0 guide truths); 09b23a68 (fix(extension): tighten the guide formats, names, and engine pointer truths); b5627639 (docs(rhythm): name the builtin origin in the shipped rhythm prose); 7d52be75 (fix(extension): shape the guide formats and name example as the grammar reads); 7aca12e9 (docs(law): point the core law at the authoring guide and rhythm); a19beb9f (feat(extension): add the layered authoring guide and builtin rhythm); f9735730 (fix(extension): isolate the check's scratch and state its exit truth); 9131ef6a (feat(extension): run the full authoring check and its live run); 146b9c17 (fix(extension): harden the authoring skeletons, check help, and tests); c21919ba (fix(extension): refuse any existing entry at the new skeleton path); e47ffd9f (feat(extension): add ctx extension new and check with the four skeletons); 12d7ddda (fix(store): ship the 1.2.0 store module and its regenerated golden); 327c3199 (test(engine): restore the help fixture's trailing newline); 9f9ea5fa (test(extensions): settle a dead container drop forward); 915a4063 (fix(extensions): name the uninstall path after a failed container drop); e1401d94 (fix(extensions): compare an aliased container's preview by its manifest name); 7a85ee13 (test: pin the guard surfaces the container owner change moved); 05da3892 (docs(extensions): teach the owned container through install, update, check and uninstall); 5731f8d7 (feat(extensions): answer for an owned container on uninstall and on a dropped update line); 0c1e5b4d (feat(store): add the internal container drop and check against a named declaration); e22e5ca2 (fix(extensions): declare a driver's container after its move and refuse a bad private name); 4aca5de6 (fix(extensions): read the container clash as one sentence and pin the no-rename and taken-alias cases); 48cc208a (docs(extensions): true the preview header to the container lines it reads); 8d7dc75d (feat(extensions): declare a manifest's containers at install with the extension as owner); bf840674 (feat(store): keep a container owner beside retired and state, and expose the internal entry); 9fee802a (docs(extensions): true the adopt fetch scope); 99b4e82a (docs(extensions): true the catalog order, the fetch scope and the ambiguity); cef4e819 (fix(extensions): true the read-only scratch and the info fetch helps); c61cbf33 (docs(extensions): carry the catalogs, search and info in the guides); 09fe2175 (fix(extensions): harden the catalog search and cache reads); a3b641f6 (feat(extensions): search every catalog and read info from the cache); c60aa88d (fix(extensions): refuse a catalog line the reader cannot use and a folder add cannot read); 247b412c (feat(extensions): configure catalogs and default the official one); ea0d644d (fix(extensions): true the preview and catalog guides and the update refusal); 5f3447fc (docs(extensions): the source forms, pins, catalogs, preview, cache, and update); 05976559 (feat(laws): sanction ctx's extension cache as its one write outside the workspace); 03a45b79 (feat(extensions): preview declarations, resolve catalog names, and update archives); ceaf698c (fix(extensions): keep a git update on its named tree and its clone); a291389e (test(extensions): pin the subfolder name check on a bare install); c4211f3e (feat(extensions): fetch git and GitHub sources, update a pin, and report drift); 2fec8877 (fix(extensions): check an archive's entries before extraction); 596cc281 (fix(extensions): name the missing download or extraction tool); 57e5b677 (test(extensions): pin the install help to the source order); 77b63c08 (feat(extensions): install from folder and archive sources through a per-machine cache); 6ed02f1f (fix(extensions): harden the phase C sweep and the census); 4acfbcca (test(governance): add the extension vocabulary census); 3be34c71 (refactor(installer): move the in-drawer catalog to catalog/ and add --extensions); 9e742b88 (docs(extensions): rename the guide and sweep the extension vocabulary); 632f1272 (test(governance): map the repository catalog file to governance); 6bfa7152 (refactor(extensions): move the repository catalog from plugins to extensions); 5e3526c6 (test(packages): pin the package refusal in every form and the top table's true coverage); 58029534 (style(engine): apply rustfmt to the extension rename); d0219d1e (test(engine): refresh the builtin help baseline for the extension rename); 4b884676 (refactor(engine): rename the installable unit to extension (phase A)); 6b13a43c (test(governance): refuse ash shebangs in the no-shell payload census); 329aa705 (docs: the module doorway replaces the library in the guides); 07334bd1 (refactor(storage): retire the module library and its four tools); 919e1c5a (refactor(worked-package): teach the notes module the ctx _data doorway); 076753da (test(ast-doc-graph): widen the alias read case to three docs); 91141946 (fix(ast-doc-graph): call the docs read verb under its installed name); 83b89081 (fix(ideas): keep every refusal that names a value on one line); 9f53d01f (test(ideas): prove the doorway path on the fixture driver); 6c123ec9 (refactor(ast-doc-graph): read the docs side through ctx docs read); 483e01fa (refactor(ideas): reach the records through ctx _data); 953cf98b (docs(docs): make the data-path guides and help true after the doorway move); f5b4a0fa (fix(docs): parse a read address by its docs component, so a repo named docs reads); 2261b4d2 (feat(docs): reach the corpus through ctx _data and add the read verb); 16b3f159 (test(base): repin the posix card's optional store.cond token); 2115f5b3 (docs(guides): name the condition's read failure in the contract rows); 15cbe95d (fix(storage): refuse a condition on a key the driver cannot read); 3bfb33eb (chore(governance): retire the core conditional lock's census rows); a7e7b08a (test(drivers): hold the fixture read after it reads the bytes); 5fa45b7c (test(drivers): pin the storage tool's run_files child state); e25cfcc3 (fix(data): serve a conditional write through the driver's store.cond); 21d635b4 (feat(drivers): declare contract 4's optional store.cond); d573f9e2 (test(laws): pin the compose swap's same-length mtime refusal); 4f19e7b7 (fix(compose): read each law fragment once and refuse its loss); b67491c0 (review(refusals): pin the durable rows and close the named leaks); 6a3700a3 (refactor(refusals): name the logical artifact and the fix); 5ca3d1f6 (fix(package): keep a quoted declaration source whole); a1202bfe (docs(engine): the two guide truths read the code); 052d99ab (fix(cli): name the extra argument after --help); 60416bb0 (fix(unit): name the page form on a malformed load page); ded0ca9d (fix(run): refuse an empty --filter= naming the flag); 24f6eef5 (fix(package): read declarations through the one configuration grammar); 19deeb9e (refactor(text): name the driver JSON body and pin the builtin mapping); 9993ce23 (refactor(engine): break the top-module cycle with shared leaves); 269a96d0 (refactor(cli): one long-flag reader for every command line); c0ffcd4c (refactor(errors): one refusal line per layer, one status_rc); fc8f2515 (refactor(text): one definition per text rule); 61b1eda8 (test(docs): pin one conventions line across two tasks); 7f354a22 (feat(docs): lead the unit nudge with the workspace conventions line); 9e562f8f (docs(review): state the 26-row lint table and the 60 unsafe blocks); c64078ae (test(governance): read the formatted point calls in the presence census); 7390d267 (test(governance): read the awk split floor from the real awk and sh set); 67893239 (test(governance): regenerate the native census for the formatted sources); 42d8cd41 (test(governance): accept base/clippy.toml in the areas and payload censuses); 8d30dece (ci: run the Rust gates in the hosted legs and name them in the test guide); c88a175c (lint(clippy): deny multiple unsafe operations per block); 97ac459b (lint(rust): deny trivial casts); a25f7ee5 (lint(rust): deny unused qualifications); 5b027a2f (lint(rust): deny elided lifetimes in paths); 8408b5fe (lint(clippy): deny the all group); 9701b1d1 (lint(clippy): deny the perf group); ee493ef5 (lint(clippy): deny the complexity group); 0bc1b540 (lint(clippy): deny the style group); 733b86e2 (lint(clippy): deny the suspicious group); d12c1816 (lint(clippy): deny allow attributes without a reason); 40259612 (build(lints): adopt the workspace Rust lint set); 842d37ed (style(fmt): format the four crates with rustfmt); 5a7dab90 (fix(test): declare the Windows fixture module's commands); and the release commit.

## [0.88.0] - 2026-12-02

MINOR: the extension protocol. A module declares its commands, hooks, filters, lifecycle lines, data format, and settings in its manifest; help lives in `help/<command>`, filter rules in `filter-rules/<name>`; any program can be a hook or a filter; a package declares its OS, needs with version ranges, a readiness probe, and ready made binaries, all checked or copied at install; a clashing module name is renamed automatically and its composed clauses are framed; a filter clash warns and `run.filter-prefer` settles it; the private `ctx _data` doorway gives a module's programs their own drawer with fingerprint-conditioned writes; a module declares `# config: owner` and ctx answers its settings verb; the ideas module moves to the manifest. The release is MINOR by the version rule: it adds sections and features and removes no field or shape from the record. Its breaks are retired declaration forms and install behaviors, each with the adopter step below. The upgrade path from v0.87.0 is the update in `docs/adoption.md`, Updating past the extension protocol, and `docs/modules.md`, Migrate a module to the declarations, carries the checklist.

### Breaking

- Script header declarations retire. A module's leading `# summary:`, `# usage:`, `# help:`, `# ctx-hook`, `# command`, `# match`, `# help-from:`, and `# subcommand:` lines declare nothing; the manifest's command, hook, filter, data-format, and config lines are the only declaration, `help/<command>` carries the help, `filter-rules/<name>` carries the filter rules, and install and uninstall are lifecycle hook lines. A module with no declaration line is unlisted, and a command bearing manifest with no `# summary:` refuses at its line. Adopter step: migrate each module; a script's leading block then declares nothing and an undeclared script is private.
- A free-text `# needs:` line refuses. A package declares `# os:` tokens, repeated `# needs: <program> [<range>] [(<version flag>)]` lines with `>=`, `>`, `<=`, `<`, or `=` over dotted numeric segments, and `# probe: <program>`; install checks them before any write and refuses an unmet OS, a missing program, a version below the range, an unreadable or timed out version, or a declared probe missing from the PATH. Adopter step: rewrite the needs lines and add os and probe.
- The hooks/probe presence file no longer runs; a package declares `# probe:`. Adopter step: move the probe from `hooks/probe` to the manifest line.
- The filter priority field retires. A `filter-rules/<name>` file carrying `priority:` is refused at its line; the first claimant by order serves with a warning naming both, and `run.filter-prefer` settles silently; identical patterns warn at install. Adopter step: drop the line and use `run.filter-prefer`.
- A module name clash auto-renames the newcomer `<package>-<module>`, the installed module keeps its name, the install says the chosen name and records `--as=<original>=<installed>` on the package line, so a fresh clone's bare install reproduces it. Only an invalid or taken automatic name refuses naming `--as`, and a storage root clash still refuses. Adopter step: check the package line of a freshly renamed module, and pass `--as` to choose.
- A module's `config_owner_verb` retires with `config-lib`; a module declares `# config: owner` and ctx serves its settings verb. Adopter step: keep the schema, declare the line, and delete the script verb that sourced the library.
- A bare program word in a command, hook, or filter line must be on the PATH and among the package's declared needs; install refuses otherwise, naming the word and the line to add. Adopter step: declare the need or use a module relative path.
- A manifest declaring a command with no `# summary:` refuses; a commandless manifest may omit it and is unlisted. Adopter step: add the summary line where a command line stands.

### Added

- The manifest declarations: `# command: <verb> <program> [<arg>...]`, `# hook: <point> [block] <program> [<arg>...]`, `# filter: <name> <program>`, `# data-format:`, and `# config: owner`, with `help/<command>` and `filter-rules/<name>` beside the manifest; a command, hook, or filter line names a module relative path or a bare PATH word, and `{module}` in an argument is the module folder.
- Any program as a hook or a filter: point hooks, module part hooks, package hooks, and driver hooks run their declared program directly, and a filter reads the ANSI stripped capture on stdin, gets `COMPACT_EXIT`, and writes the shortened output, its stderr discarded.
- The package host declaration: repeated `# os:` tokens, repeated `# needs:` with ranges and a version flag, `# probe:`, and repeated `# binary: <installed path> <platform> <file>` over the six release triples; the matching binary is copied at mode 0755 with its record line and root anchored ignore line, and the uninstall removes it.
- The private `ctx _data` doorway: a module's own programs reach their declared data by the `CTX_MODULE` and `CTX_MODULE_DIR` tag, with get, put, list, delete, batch, scan, search, root, fields, record-get, record-put (create only), record-set (update only), and record-check, every call at the storage resolver with the caller's namespace.
- Conditional writes: `--if-match=<fingerprint>|absent` on put, delete, and record-set, and an `if-match=` line on a batch action; the fingerprint is the core's lowercase SHA-256 of the value bytes; a changed value refuses `ERR_CONFLICT`, absent meeting present refuses `ERR_ENTITY_EXISTS`, and a conditioned batch refuses whole.
- `store.cond`, the private posix conditional put and delete under the namespace lock; the core's own lock for an external driver's conditioned batch; the guarded lock removal, takeover, and owner checked release behind `lockdir`; and the five lock families.
- `run.filter-prefer` and the filter clash warning naming both claimants; `# config: owner` and `ctx <module> config load`, `get`, `set`, `unset`, and `schema` over the installed name, the alias under `--as`; the automatic rename and the composed framing of a renamed module's clauses and header; and `ctx docs query <repo> <slug>` for a whole doc.
- The package and module reader answers: `ctx _package` os, needs, probe, and binaries, and `ctx _module` commands, hooks, filters, data-format, and config; catalog and info resolve every need and answer `{program, range, found, met}`.

### Changed

- The five packages move to docs-discipline 1.12.4 (sh and awk, a git probe), ast-doc-graph 1.6.3 (bash and sqlite3 with its FTS5, runner, and TypeScript probe), git 1.1.2 (git), toolchain-filters 1.1.2 (awk), and starter-rhythms 1.1.2 (no needs); docs-discipline and ast-doc-graph keep a declared probe, git and toolchain-filters retire theirs, and starter-rhythms declares none.
- `ctx package catalog` and `ctx package info` run no declared probe by default and read not run; `--probe` opts in on the human's go, `--no-probe` is the explicit skip, `--probe` with `--no-probe` refuses, and install still runs the feature probe. A caller that read a package's declared readiness from either verb without a flag passes `--probe` after this release.
- Help renders from `help/<command>` files, a commandless manifest stays silent and unlisted, and the filter order is the run module's builtin table, then the workspace modules, then the extension modules, each by name.
- The install order gained the host and needs check, the bare program check, the feature probe, and the binary copy before the overlay, and the package verbs write the automatic name to the package line; the module folder carries its help files and filter rules, and a module part hook runs its declared lifecycle program directly.
- The ideas module (this repository's workspace module) moves to the manifest declarations at 1.2.0, its seven verbs declared as command lines with their help files; a workspace holding its own copy updates it with the binary in the same act, before any of its verbs runs.

### Fixed

- `install.sh` reads the archive on stdin, so a path holding a backslash cannot make the checksum tool escape the sum and refuse a matching download.
- A batch condition line that names no fingerprint, repeats, or sits outside an action is refused under both drivers; the configuration and namespace locks no longer lose an update to a waiter's takeover, since every removal runs under an OS held guard file and a release removes only its own holder's lock.
- The docs plugin's get help points a whole doc at `ctx docs query`, the toolchain-filters README names the filter clash and the manifest only scan, the package help states the automatic rename and lists `--probe`, and the run, modules, plugins, and adoption guides state the released behavior.
- The riders: a failed install removes what it placed or leaves a stage note the next run settles, so a rerun with a good source installs, and the Windows fresh-workspace guard refuses either placed name; `ctx run` stops its wrapped command and its filter child when the runner receives a hangup, interrupt, or termination, in a group or job the runner controls, exiting 129, 130, or 143 with no orphan, while a terminal held run keeps the caller's group; every declared program starts through the entry child setup, carrying the caller's ignored SIGPIPE and blocked mask; and `ctx package catalog` and `ctx package info` run no declared probe by default, so the read only promise is true, with an explicit `--probe` opting in.

### Removed

- The script header reader and its fallbacks: the scripts summary scan, the hooks folder scan, the `filters/*.awk` scan, the help-from header arm, and the `scripts/<verb>` dispatch.
- The filter priority field, the hooks/probe presence path, the free-text needs line, and the module name clash refusal.

Commits in the range: c6ab3d72 (feat(engine): read the manifest declaration lines); 29798c47 (feat(engine): read help files and filter rules); 7b02393a (feat(engine): answer the engine paths from the manifest); 503d9fa3 (fix(engine): keep the old hook path for a folder with no manifest); fbdcb4f6 (test(governance): class the declared program launches and help writes); 25d5b343 (docs(modules): teach the manifest declarations and the old path); 764b9669 (fix(engine): refuse a filter program that normalizes to its rules file); 315aca1f (docs: correct the manifest declaration guides); 9e477dcb (refactor(docs-discipline): declare the module surface in the manifest); 1f9ca7ae (refactor(ast-doc-graph): declare the index and query commands in the manifest); 09cfe84d (refactor(toolchain-filters): declare the five filters in a module manifest); cabb2268 (test(packages): read the toolchain-filters module part); a6c89ea4 (refactor(worked-package): declare the notes commands and install line); 59a066f1 (docs: teach the shipped modules' manifest declarations); 36adbdbd (test(governance): read the manifest commands and skip help prose); a5ba6d49 (fix(test): read the shipped filter patterns from the rules files); 016c6a54 (test: build fixture modules from manifests); d6ea23bf (test: declare the remaining fixtures and census the manifests); 00d37b63 (test: finish the literal fixture plants); e85455aa (fix(test): declare the last two filter fixtures from their manifests); dea69e14 (fix(test): insert fixture declarations before a description block); ed00cfeb (feat(ideas): declare the workspace module's verbs in its manifest); a2102964 (refactor(engine): remove the script header reader and its fallbacks); c267d84e (docs: teach the manifest as the only declaration); 0396d696 (docs(modules): tell the compose's module set from discovery); 2f9d4c0d (docs(test): read the tests guide true after the header removal); 93b0bc9d (docs(engine): describe help as the help file reads it); 5de8c0b8 (feat(engine): answer a module's declared config verb); a9d6edba (docs(modules): teach the declared config verb); 06691a73 (docs(docs): point get at the whole doc read); 9dc70db5 (test(engine): pin that a refused config line writes nothing); 784f3def (docs(modules): qualify where the config verb is listed); 5c6fe7b4 (feat(engine): check declared package host needs and probes); be618bb8 (docs(guides): state the package host needs and probe contract); 48920a37 (fix(engine): name the needs field in its empty line refusal); 8af451d2 (fix(engine): run a feature probe after the package checks); 21ea9b84 (fix(engine): refuse a declared probe missing from the PATH); fa33916f (docs(engine): name the declared probe in the engine guide); 4dcd68b9 (docs(engine): state that --no-probe still resolves needs); c8cc6f81 (feat(engine): check a module part's declared programs at install); a206dd4a (test(hooks): prove a point hook in a non shell language); 02841357 (test(filters): prove a filter in a non shell language); 69cdb70a (docs(engine): state the install program check and any program hooks and filters); 256bb0d3 (test(docs): declare the sh need in the alias install fixture); 1d9bbb1f (fix(engine): check a declared program word against the PATH); f202c4ee (test(packages): pair the undeclared bare word with its declared twin); 3bf3e72e (feat(storage): check a write's condition under the guarded lock); 5c86f9fc (feat(engine): add ctx _data, the private doorway to a module's drawer); 3802f270 (docs(guides): teach the doorway, its conditions, and its records); 3322a29a (test(governance): class the doorway and lock lines in the censuses); d84269fe (test(drivers): prove the storage move carries a module drawer); b678b78d (fix(engine): refuse a malformed batch condition line); 6914ba33 (test(engine): pin the record-set answer fingerprint); 04018a4a (test(engine): pin the condition check inside the namespace lock); 1004eb2b (feat(engine): read the package binary line); dc194cc8 (feat(engine): install the matching package binary); b5b09b55 (docs(guides): teach ready made package binaries); a5ccefbc (fix(engine): keep the platform seam out of hook environments); 28722b56 (fix(engine): keep the extension root's ignore file whole across a re-install and a rollback); c8bafaec (docs(engine): name the binaries field in the package manifest list); 51177e8f (feat(engine): rename a clashing module automatically); ee2a8d61 (feat(engine): frame a renamed module's composed clauses); 8991733e (feat(engine): settle a filter clash by order or run.filter-prefer); bd4e8cb4 (docs(guides): teach the clash rename, its framing, and filter preference); b7c2aefa (test(laws): pin the unrenamed workspace module unframed); bb4719d1 (test(packages): pin a bare install's automatic name on its package line); 6421bf07 (test(packages): read a kept name and a failing bare install under the rename); 03bbabbb (docs(toolchain-filters): name the filter clash and the manifest-only scan); 6847333e (test(packages): pin a part named exactly after a renamed module); 60fd45d0 (docs(modules): repair the automatic rename sentence); 232f5140 (fix(installer): read the archive on stdin for its checksum); e61ddd48 (test(installer): install from a folder named with a backslash); 6a4ecf88 (fix(installer): settle a failed install back to a clean target); 3664f821 (fix(installer): refuse either placed name in the fresh-workspace guard); 8906b61d (fix(installer): require the host placed name in a --from source); f00b7223 (fix(installer): refuse when the checksum tool cannot read the archive); 5880bd31 (fix(installer): restore a pre-existing config and extensions after a failed install); 849387c9 (fix(run): stop the runner's children when the runner is signalled); ec360260 (fix(run): keep the caller's group when a run holds the terminal); 6c4121f7 (fix(governance): update the native census for the run signal fix); 8aa99e86 (fix(engine): start declared programs with the caller's signal state); 8c86a0e1 (fix(package): run no declared probe without --probe); e46e6343 (fix(help): show --probe in the package rows and the automatic rename); 19f859f0 (chore(release): v0.88.0); 4b57791c (docs(release): carry the v0.88.0 update, the probe default and the run signals); and the release commit.

## [0.87.0] - 2026-12-01

MINOR: the five builtin modules answer inside the native binary, a feature install and uninstall settle across a kill, and Windows joins the shipped platforms. The unit, store, lane, rhythm and run modules ship no script: the unit module's data program and its seven awk libraries, the three unit libraries (`lib/verb.sh`, `lib/render.awk`, `lib/migrate.awk`), the store, lane and rhythm scripts, and the run module's folder leave the payload, and `ctx run`'s diff, list and log filters become stream functions in the binary. `ctx lane create` refuses a report section name an address cannot carry, where the shell accepted it; a module filter's `# default` header retires with the builtin fallback; and `ctx unit migrate` keeps only `--sweep`, the old forms left to v0.85.0's binary. A feature install, upgrade, kept data take back or uninstall is all or nothing across a SIGKILL: the run's plan, backups and record are on stable storage before its first move, and the next install, uninstall or bare install settles a dead run before it starts, rolling back when the record did not land and finishing forward when it did, with a live run's note never touched. Windows x86_64 and arm64 archives ship from this release, each only after its hosted Windows cargo test and 12-step archive smoke pass, installed under Git Bash with Git for Windows the one prerequisite; the core, docs-discipline, git, toolchain-filters and starter-rhythms run there, and ast-doc-graph, the PowerShell installer, console control cleanup, long working folders, and `ctx init` and `ctx migrate` wait for v0.91.0. The loader opens every context with its boot guard, a closer in the record is a compressed replacement for what it closes, and the release gate runs the crate tests before the behavior suite. Measured on one Apple silicon host against v0.85.0: `ctx help` about 18 times faster, a unit load about 21, a board about 29, a journal record about 20, and a 1000 put batch about 181. This release breaks the builtin modules' shell files, a workspace that sourced the unit libraries, a module filter's `# default` header, the old `ctx unit migrate` forms, a feature install's crash handling, and the Windows shell extensions' limits; Breaking names each with what an adopter does.

### Breaking

- The builtin modules answer in the binary, and their shell files leave the payload: the unit module's data script and its seven awk libraries, the three unit libraries (`lib/verb.sh`, `lib/render.awk`, `lib/migrate.awk`), and the store, lane and rhythm scripts are gone, and the run module ships no folder. A workspace, module or script that sourced one of the unit libraries has no replacement in this release; the public doorways are the `ctx unit` verbs. A call to a builtin's script by path runs the binary where that path remains, and refuses naming the verb otherwise. Adopter step: replace a sourced unit library call with its `ctx unit` verb.
- `ctx lane create` refuses a report section name an address cannot carry (a letter or digit, then letters, digits, underscore or dash) at rc 1 naming the fix; the shell accepted the name, and the section never resolved. Adopter step: write the section as `NAME :: text`.
- A module filter's `# default` header retires with the builtin `log` fallback: a drawer whose filter pack declared it loses the declaration, never a selection, and a module can no longer displace the builtin default. Adopter step: drop the line; a name or the selection notices choose the filter.
- `ctx unit migrate` keeps only `--sweep`: the root move, the pointer rewrite, `--forward`, the census and the residual scan stay on v0.85.0, and the native verb refuses every other form rc 1 naming v0.85.0. Adopter step: before updating, run `ctx unit migrate --all` (or `<unit>`) on v0.86.0's shell verb for a drawer in the deprecated root or with old pointers; `--sweep` stays the leftovers sweep under its consent.
- A feature package's install, upgrade, kept data take back and uninstall are all or nothing across a kill: the run's plan, backups and record are on stable storage before its first move, and a crash stage written before this release carries no plan and is swept; a partial overlay it left still meets the existing non-recorded file refusal. Adopter step: rerun the install or uninstall; a dead run settles before it starts.
- A failed or signalled uninstall removes the record before its data deletes: the package can read removed and still declared, with one line naming the install that makes the declaration true or the configuration line to remove, and the next run finishes the deletes and the compose. Adopter step: run the named install or remove the named line.
- Windows: the shell extensions run under Git for Windows with the limits the guides name (a CRLF checkout's body reaches sh with a trailing CR on each line and compound statements can fail; an interpreter found nowhere answers 127 naming it; `ps`-dependent cases do not run). The shell release v0.85.0 is not supported on Windows. A running `ctx.exe` cannot be replaced while it runs, so update with no ctx of that drawer started. Adopter step: install from the platform archive under Git Bash, or stay on v0.86.0 on a POSIX host.

### Added

- Windows archives: `contexture-x86_64-pc-windows-msvc.tar.gz` and `contexture-aarch64-pc-windows-msvc.tar.gz`, each built and tested on its hosted runner (cargo build, `cargo test`, the archive assembly and a 12-step smoke) before its upload, and named hosted tested and unverified on a real machine in the release notes; a Windows asset whose run fails leaves the release without it, and the release never waits. Git for Windows is the one prerequisite (git, Git Bash, sh, bash, gawk, sed, grep, coreutils); `install.sh` maps the MINGW, MSYS and Cygwin forms to the Windows triples, and the archive places `ctx.exe` at every placed path.
- The four unix archives keep v0.86.0's shape: macOS on Apple silicon is verified by the release gate, and macOS on Intel and the two Linux builds are built but unverified.
- The native filters: `ctx run`'s diff, list and log answer as stream functions in the binary with the same output bytes and the same selection notices naming diff.awk, list.awk and log.awk as v0.86.0; a drawer holding no run filter still answers all three, and the run module ships no folder.
- The installer settle: a feature install, upgrade, kept data take back and uninstall carry their plan, backups and new record on stable storage before their first move, and the next install, uninstall or bare install of the package settles a dead run before its preflight; a live run's note is never touched, a stage that carried no note is swept, and a pid reused after a note was written is read dead by its start time.
- The release gate's crate half: `bun run test:prerelease` runs `cargo test --locked --manifest-path ../base/Cargo.toml` and then `VITEST_PRERELEASE=1 vitest run`, so the tests of what replaced the shell run in the gate from this release on.

### Changed

- The record layer, its unit lock, the nine read verbs, the nine write verbs, transfer, diagnose, `ctx unit migrate --sweep`, the store with its typed records and config verb, the lane, the rhythm and `ctx run`'s filters answer in the native binary with v0.86.0's bytes, refusal lines and exit codes; measured on one Apple silicon host against v0.85.0: `ctx help` about 18 times faster, a unit load about 21, a board about 29, a journal record about 20, and a 1000 put batch about 181.
- The installer runs in the engine's process: a hangup, interrupt or termination sent to `ctx` alone unwinds a driver package's run and stops a feature package's run at its next step (exit 129, 130 or 143), and the help texts say what stands.
- The Windows minimum: the path and root grammar, `.exe` placed names, file-based liveness with the five-second reused-pid rule, job-object bounded children, the rename retries, the staged stdin handoff, local time, `batch_recovery` on Windows, and the launcher and lookup (`sys::program`, `sys::which`, PATH and PATHEXT for `ctx run`, the Git for Windows root first, the 127 line).
- `release.yml` gains the Windows job beside the unix builds: each Windows row runs its tests and its archive smoke before it uploads, and publish needs only the unix build's success and attaches each Windows archive present; `test.yml` runs the same legs, informing.
- The guides: README, `docs/adoption.md`, `docs/the-engine.md`, `docs/modules.md`, the storage core README, and `ONBOARDING.md` state the native builtins, the Windows archives and their Git for Windows prerequisite, the launcher, the liveness rule and the installer's guarantee.
- The loader's boot guard: every first message starts the boot, whatever it says, a compaction summary or a continue included; compose alone is not a boot. Adopter step: none; the archive carries the new loader.
- The unit laws' closer rule: a closer is a compressed replacement for what it closes, never a pointer; a task's completion folds its execution events into its receipt; a new boot supersedes the handoff it resumed from. Adopter step: none; existing closers and folded entries read as before.
- `tests/README.md` and the operations doc name the gate's two halves; the agent-facing corpus is reconciled to this release in its sweep.

### Fixed

- A stored container declaration whose lines end CRLF reads as its LF twin again, while every write lands LF.

### Removed

- The unit module's data script and its seven awk libraries, the three unit libraries (`lib/verb.sh`, `lib/render.awk`, `lib/migrate.awk`), the store, lane and rhythm scripts, and the run module's folder.
- The module filter `# default` header and the run selection's module default loop.
- The old `ctx unit migrate` forms beyond `--sweep`.

## [0.86.0] - 2026-11-29

MINOR: the engine and the storage core become one native binary. The shell `ctx`, the configuration library, the package installer and uninstaller, the composer, and the storage core's tools (the data reader, the posix driver, the resolver, the move engine, the key clearer, and the behavior test) give way to one Rust binary placed at `.contexture/ctx`, at each storage path it replaced, and at a private entry `.contexture/engine`, answering each by the name it is invoked under; the record, the store, the corpus, and the ideas stay in the same files, so the data moves nothing, and the builtin modules' verbs stay POSIX sh and awk scripts this release. Each GitHub Release from this one carries the binary for four platforms as archives with a `SHA256SUMS` over them, and `install.sh` picks and checks the archive for its platform: macOS on Apple silicon is verified, macOS on Intel and Linux x86_64 and arm64 are built but unverified, and no Windows asset ships, so a host the binary does not serve stays on v0.85.0, the last shell release. Measured on one Apple silicon host against v0.85.0, `ctx help` runs about 16 times faster, a module verb dispatch about 7, and a 1000 put batch over 100. Under it: a posix batch stays all or none through a crash; every file the engine reads reads alike in LF and CRLF, and a root `.gitattributes` keeps the repository LF; a new key Windows cannot store is refused; each hook runs with its own module's identity; `ctx --version`. The sqlite storage driver package and `ctx unit fold` are removed. docs-discipline moves to 1.12.1, ast-doc-graph to 1.6.1, and git to 1.1.1; starter-rhythms and toolchain-filters are unchanged; storage-sqlite leaves the catalog; the unit module stays at 0.3.0 and the store module at 1.1.0. This release breaks the runtime's form, the shell files a script could run by path, a workspace module verb built on the configuration library, the sqlite driver, the fold verb, new keys Windows cannot store, and several narrow readings: Breaking names each with what an adopter does, and the update runs in the order its first item gives.

### Breaking

- The update from v0.85.0, in this order, each install on the human's go at the act (docs/adoption.md, Updating, carries the whole path). On v0.85.0 first: when `.contexture/ctx unit migrate --dry-run --all` shows a move, run `.contexture/ctx unit migrate --all`, so no old record shape crosses to the native engine; with `storage-sqlite` installed, uninstall it with `--backup-old` or `--delete-old`, which moves every namespace back into posix (its database ignore lines can go after). Fetch the upstream tags and read the version live in the drawer with the payload compare. In a new scratch folder (`mkdir -p .contexture/tmp/<name>`), download the tag's archive for your platform, `contexture-<triple>.tar.gz`, and the release's `SHA256SUMS` from the tag's GitHub Release, check the sum (`grep ' contexture-<triple>.tar.gz$' SHA256SUMS | shasum -a 256 -c -`, or `sha256sum -c` in its place), and extract it with new modification times (`tar -x -m -z -f contexture-<triple>.tar.gz`). Then, from the repository root and before the copy, delete every payload path the range removed and each folder those deletes leave empty (`git diff --name-only --no-renames --diff-filter=D v0.85.0 v0.86.0 -- base/ | sed 's|^base/||' | while IFS= read -r p; do rm -f "$p"; rmdir -p "$(dirname "$p")" 2>/dev/null || :; done`): the list names the shell `.contexture/ctx`, `config-lib`, `package-install`, `package-uninstall`, `laws/compose`, the unit module's `fold` verb and its seven `fold-*.awk` libraries, and the storage core's `store-data`, `driver-resolver`, `store-clear`, `store-move`, `driver-behavior`, `drivers/posix/driver`, `store-key.awk`, `store-search`, and `store-search.awk`; the copy brings the binary back at seven of those paths, so deleted after the copy they would leave the drawer without its engine. Copy the drawer and the loader (`cp -R .contexture/tmp/<name>/base/.contexture/. .contexture/ && cp .contexture/tmp/<name>/base/AGENTS.md AGENTS.md`); never apply `base/Cargo.toml`, `base/Cargo.lock`, or `base/crates/` from a tag tree or a checkout: they are the binary's sources, and the archive leaves them out. Verify with `.contexture/ctx --version`, which names v0.86.0, and a `cmp` of `.contexture/ctx` against the extracted `base/.contexture/ctx`. Refresh the vendored catalog from the archive's `plugins/` (without `plugins/*/tests/`), the `storage-sqlite` folder removed, and re-install each package whose version changed (docs-discipline 1.12.1, ast-doc-graph 1.6.1, git 1.1.1). Run `.contexture/ctx compose`, then the payload compare against the extracted archive's `base/.contexture`: it prints no missed delete. Disable or port a workspace module verb that sources `config-lib` (below). Add the LF block to the root `.gitattributes` and renormalize only the files it covers (Added). An unfinished fold start can no longer finish: find it with `.contexture/ctx unit search "FOLD START" --all` and close it with `.contexture/ctx unit record <unit> --what="the unfinished fold start closes" --closes="<slug> (dropped: the fold verb retired)"`. Harness permission rules naming `.contexture/ctx run` keep working, since the binary answers at that path.
- The runtime is one native binary. The engine (discovery, help, dispatch, the hook runner, `ctx run`, `ctx search`, `ctx compose`, the configuration owner, and `ctx package` with its installer and uninstaller) and the storage core's tools are one Rust binary at `.contexture/ctx`, at the storage core's `store-data`, `driver-resolver`, `store-clear`, `store-move`, `driver-behavior`, and `drivers/posix/driver`, and at the private entry `.contexture/engine`; every command keeps v0.85.0's lines and exit codes but for the changes this section names, held by the behavior suite that drives `ctx` from outside. No tag tracks the binary: a release's platform archive carries it, and a checkout holds it only after `bun run build:native` from `tests/`. A host no archive serves (Windows among them) stays on v0.85.0, the last shell release, which runs wherever a POSIX shell does; `install.sh` names `--tag=v0.85.0` there. Adopter step: the update of the first item; run `.contexture/ctx` directly, never through `sh`.
- A drawer tracked in git must not carry the engine: the native binary serves one platform and chip, so at the placed paths a teammate on another platform or chip would check out a `ctx` that cannot run there. Adopter step: untrack those paths (`git rm --cached` each), add the ignore lines, and let each member run `install.sh` for their own platform (docs/adoption.md, Topology and gitignore choices, the engine paragraph); until v0.90.0 installs `ctx` once per machine this is the same rule in a smaller form, and the record, the store, and the corpus read the same either way.
- Gone from the drawer and no longer runnable by path: `package-install`, `package-uninstall`, `config-lib`, the composer `laws/compose`, and the storage core's `store-search`, `store-search.awk`, and `store-key.awk`. Adopter step: a script that called one runs the `ctx` verb fronting it (`ctx package install`, `ctx package uninstall`, `ctx compose`, `ctx config`, `ctx search`).
- A workspace module verb that sources `config-lib` for `config_owner_verb`, as the v0.85.0 module guide taught, stops working: the configuration library is gone and the configuration owner is native. `ctx config load`, `get`, and `schema` still read the module's schema and settings. Adopter step: disable or port such a verb until a declared replacement ships.
- The sqlite storage driver package leaves official support and the catalog: `install.sh --plugins=storage-sqlite` and `ctx package install storage-sqlite` refuse rc 1 as unknown, and a `storage.database` line reads as an undeclared key. The driver contract and the move engine stay for third party drivers; the suite's second driver is a fixture package that never ships. Adopter step: uninstall storage-sqlite on v0.85.0 before the update (the first item).
- `ctx unit fold` is removed (`plan`, `fetch`, `check`, `finish`, and the unit law's folding protocol); it refuses rc 1 as an unknown verb. Old fold receipts, consolidated entries, and the `folded` verdict read, list, audit, and close as before. Adopter step: close an unfinished fold start (the first item).
- Keys Windows cannot store are refused on every OS: a new key segment ending in a dot, or whose part before its first dot is CON, PRN, AUX, NUL, COM0 to COM9, or LPT0 to LPT9 in any letter case, refuses at `store.put` and a batch put, rc 1 `ERR_INVALID_ARGUMENT`, so a unit, lane, store record id, idea, or doc slug named that way is refused when created. Keys stored before stay fully usable; only a new one is refused, so a deleted one cannot be made again. A third party driver package does not get the rule from the resolver's dispatch gate, and the behavior test has no step for it; a driver storing keys as file names refuses them itself. Adopter step: name new records otherwise.
- A `store.batch` `value_b64` decodes as strict RFC 4648 base64 with padding: a truncated or nonstandard value refuses as malformed. Adopter step (tool authors): send padded standard base64.
- The configured driver is read in the configuration grammar alone; the reduced fallback reader is gone, so a key with an inner blank is no `storage.driver` key and a malformed quoted value falls through to `session.storage.driver`. Adopter step: write `storage.driver` as the configuration grammar reads it.
- A wrapper around a private entry keeps that entry's name, since the binary answers by the name it is invoked under (a copy named `driver-resolver` in a folder of its own works; under any other name it refuses rc 2 naming the entries). Adopter step: keep the name.
- Module identity: a module verb receives `CTX_MODULE`, its installed name (the alias under `--as`), overwriting any exported tag; each point hook and each module part hook runs with its own module's `CTX_MODULE` and `CTX_MODULE_DIR`; package hooks, the readiness probe, and driver hooks run with neither, and no hook kind inherits another kind's variables (`CTX_DIR`, `CTX_HOOK_POINT`, `CTX_SCRATCH_ROOT`, the driver variables, `ctx package`'s private answers); filters run without a module tag or folder. Adopter step: a hook that relied on the firing verb's folder reads its own.

### Added

- `ctx --version` prints one line, `ctx <version>`, the version the binary was built as, inside or outside a workspace.
- Platform archives: each GitHub Release from v0.86.0 carries the native `ctx` for four platforms as `contexture-<triple>.tar.gz` (`aarch64-apple-darwin`, `x86_64-apple-darwin`, and the static `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`) with a `SHA256SUMS` over them, each archive holding `base/AGENTS.md`, `base/.contexture` with the binary placed, and `plugins/`; every entry of an archive belongs to uid and gid 0 with no account name, so an extraction as root leaves the files root's. macOS on Apple silicon is verified: the release gate runs the whole suite there before a release; the other three are built but unverified, never run by a test. No Windows asset ships.
- `install.sh` picks the archive from `uname -s` and `uname -m` for a tag from v0.86.0 on and checks it against the release's `SHA256SUMS` before it installs anything (rc 2 on a mismatch or a missing line); a platform with no archive refuses rc 1 naming the shipped platforms and `--tag=v0.85.0`; a tag before v0.86.0 installs from its source tarball as before; the check needs `sha256sum` or `shasum`, and `--from` takes a release's platform archive. A shell running under Rosetta on Apple silicon installs the native Apple silicon archive, read from `sysctl.proc_translated`, not the translated Intel one.
- The repository's release workflow (`.github/workflows/release.yml`): a `v*` tag builds each platform's archive, attaches every archive and `SHA256SUMS` to a draft Release, and publishes it once all are there; a manual dispatch builds the archives alone. Hosted macOS and Linux test legs (`.github/workflows/test.yml`) build `ctx` and run `cargo test` and every vitest project on pushes to main and on pull requests; they inform and never gate a release.
- A root `.gitattributes` (`* text=auto eol=lf`), so a checkout or an archive of a tag carries LF under `core.autocrlf=true`, and the adoption guide's marked LF block for a workspace's root `.gitattributes`, which keeps contexture's text LF and commits a stored CRLF value as LF; a deny by default workspace whitelists `!.gitattributes` after `!.gitignore`, and renormalizes only the covered files (`git ls-files -z -- .contexture AGENTS.md AGENTS.workspace.md AGENTS.local.md CLAUDE.md GEMINI.md | git add --renormalize --pathspec-from-file=- --pathspec-file-nul`, git 2.26 or later), then reviews the staged diff.
- Maintainer tooling: `bun run build:native` from `tests/` builds the binary and places it (the suite does it before any test), `bun run release:archive <triple> <binary> <out>` assembles one platform's archive and its sum line, `bun run bench:storage` times the storage core, the fixture storage driver package under `tests/` is the suite's second driver (`bun run test:driver-smoke`), and the suite proves the engine starts no sh or awk of its own and holds every Rust write, drawer literal, and process launch to the native census.

### Changed

- Speed, measured on one Apple silicon host against v0.85.0: `ctx help` about 16 times faster, a module verb dispatch about 7, `ctx run` about 10, a hook point about 6, `ctx config get` about 13, `ctx package list` about 8, `ctx unit search` about 4, a unit load and a journal write about 3, and a 1000 put batch and `ctx store search` over 500 records over 100 times.
- `ctx compose` composes in process: a CRLF checkout composes the same layer as an LF one (header checksums included), a CRLF install record's fragment and a CRLF overlay's duplicate slug read as their LF twins, `--check` writes nothing, a layer path that is a folder refuses rc 2, a NUL byte in a law fragment stays in the layer, and a missing or unenterable laws folder refuses rc 2 naming `.contexture/laws/core.md`.
- Every file the engine and the storage core read reads alike in LF and CRLF (law sources, overlays, manifests, data files, the configuration and its schemas, install records, kept origins); new content is written LF; a reinstall over a CRLF install record is an update, and its uninstall removes every file.
- A `store.batch` on the posix storage stays all or none when the process running it dies mid commit: its undo log is on stable storage before its first change, and the next `ctx` call that writes the namespace or reads its records rolls the half done batch back, then removes its leftovers. A batch that cannot be rolled back is kept, and every write of that namespace refuses `ERR_STORAGE_WRITE` naming it until it can be; a stage whose writer is still alive refuses the write `ERR_STORAGE_LOCKED` naming the namespace and the pid. Each batch pays one full disk sync (about 5 ms on macOS). Third party drivers are not changed.
- `ctx package install` and `uninstall` run in `ctx`'s own process: a hangup, interrupt, or termination sent to `ctx` alone unwinds a driver package's run and stops a feature package's run at its next step (exit 129, 130, or 143); an install stopped after its record lands stays installed but undeclared until a rerun finishes it, and an uninstall stopped once its files are removed still recomposes and keeps its package line. The package help texts say so.
- Bounded children (a module's search, a verb's computed help, a driver package run's long steps) run in a process group of their own, stopped whole past their bound; an engine killed outright leaves the group noted and the next command stops it, never a process that reused its id; a group whose leader is gone is left running with one stderr line. The next command also clears the scratch a killed package install or uninstall left.
- The start keeps the caller's state: a storage answer whose stdout is closed refuses rc 2 (a listing included), and a put, delete, or batch whose stdout is closed answers rc 2 though its write landed; a closed stdin refuses a put or batch rc 2 instead of storing an empty value; help and `ctx run` pass a refused write over, as the shell did; a hangup, interrupt, termination, or SIGPIPE the caller ignored stays ignored, and a signal the caller blocked stays blocked, into every program `ctx` starts.
- `ctx run` selects filters with its own matcher, equal to the one true awk on POSIX forms: collating and equivalence forms and unknown class names carry no special meaning, as in that awk, and a pattern that awk refuses, a bound above 255 among them, selects nothing; filters still run as `awk -f`. It answers the command's exit code where v0.85.0 ended rc 1 because its own stderr or a filtered stdout could not be written; a command that cannot be executed reads 126 (127 when not found); a refused raw write is no longer named on stderr.
- A module verb that cannot be executed prints one `ctx: <path>: Permission denied` or `ctx: <path>: not found` line, rc 126 or 127, where v0.85.0 printed two lines and, for a bad interpreter, ended rc 1: a `#!` naming a missing interpreter (a CRLF checkout's `#!/bin/sh` with its CR) exits 127, and one whose interpreter is a folder 126. Discovery's warnings print in byte order whatever the locale.
- The configuration owner is native: a one of setting compares values as written (`01` no longer passes for `1`); a configuration key holding a tab reads whole (`ctx config load` names it whole where v0.85.0 cut it at the tab); a workspace module whose name only a unit script's late or blank summary line names now has its configuration read, and one named by a dotted unit verb no longer does.
- The data reader checks a data file's field lines itself and writes no scratch; a data file it cannot read refuses rc 2 naming its namespace; it compares install record names as text.
- The posix driver: a read makes no scratch folder; an output that refuses the answer answers rc 2 (`the answer cannot be written`); a hangup, interrupt, or termination ends a call at once, also while a put still reads its payload.
- The resolver names a driver it cannot run as `<resolver>: <path>: <reason>`, without a line number; an optional capability token is never glob expanded.
- The move engine, the key clearer, and the behavior test start no sh or awk; the behavior test keeps its 100 steps (no reserved name step), removes its work root even when a candidate part holds a read only folder, and names its NUL value keys `a/nulbytes` and `g/nulbytes`.
- The fold's removal frees the name `fold` for a workspace module; computed help (`# help-from: code`) stays served with no shipped verb using it.
- docs-discipline 1.12.1 and ast-doc-graph 1.6.1 (wording: no sqlite in their READMEs and examples), git 1.1.1 (its law whitelists `.gitattributes`).
- `README.md`, `docs/adoption.md`, `docs/the-engine.md`, `docs/modules.md`, `docs/plugins.md`, `docs/the-record.md`, `base/.contexture/ONBOARDING.md`, the storage core README, and `install.sh` describe the native binary, the platform archives with their sum check, and the build from a checkout. A checkout's `base/` no longer copies whole onto a drawer: build the binary first (`bun run build:native` from `tests/`) and copy `base/.contexture` and `base/AGENTS.md` alone.
- Maintainers: `base/` holds the Rust sources (`base/Cargo.toml`, `base/Cargo.lock`, `base/crates/`), never shipped; the build writes to `target/` at the repository root and needs stable Rust (`rust-version` 1.93); `bun run test:drivers` runs the drivers project alone, `test:storage-sqlite` and the sqlite smoke project are gone, and the pre-release set needs `sqlite3` with FTS5 for the code graph alone; shell lock waits are proven by poll counts; the docs plugin's walk builds and places the native `ctx` first; the tag's source archive carries no binary.
- The repository's own workspace overlay (not shipped): the ship breath builds `ctx` from the staged tree, its version equal to the tag's, before the release gate, and the tag starts the release workflow; test-scope allows the hosted macOS and Linux legs, which inform and never gate.

### Removed

- The shell engine `.contexture/ctx`, the storage core's shell tools (`store-data`, `driver-resolver`, `store-clear`, `store-move`, `driver-behavior`, `drivers/posix/driver`), each now the binary; `config-lib`, `package-install`, `package-uninstall`, `laws/compose`, `store-key.awk`, `store-search`, and `store-search.awk`; `ctx unit fold` with its script and its seven `lib/fold-*.awk` files; the `storage-sqlite` package; `bun run test:storage-sqlite` and the sqlite smoke project; the SQLite storage line of `install.sh`'s interactive frame.

### Fixed

- A driver package's format change whose move in fails or is stopped after its move out passed leaves the record in posix with posix configured; v0.85.0 pointed the configuration back at the driver whose old storage it had just retired, so the record read empty and nothing recovered it.
- A driver package run stopped right after its old copy step no longer blocks every later driver package run.
- The configuration writer no longer loses updates under heavy concurrency (the v0.85.0 shell writer could, by its stale lock takeover) and leaves no stage file on a signal; `ctx store config set` and `ctx search config set` into a configuration that is a folder refuse rc 2 (`cannot write the workspace configuration`), where v0.85.0 answered rc 0 and left the value in a stage file inside that folder.
- A put or batch put onto a key whose stored file is a folder refuses rc 2 `ERR_STORAGE_WRITE`, where v0.85.0 answered rc 0 and lost the value; leftovers and sweep byte counts include files whose names hold non ASCII bytes.
- A hangup, interrupt, or termination of a resolver call that staged a put or batch also stops the capability handshake in flight and removes its scratch.
- A wrapped command word opening with a dash (`ctx run -- -<command>`) no longer ends `ctx run` rc 1 on a `basename` usage error with its output lost.
- A module whose scripts folder holds an unreadable file now lists and dispatches its readable verbs, where v0.85.0 refused them rc 1.


Commits in the range: b31d227 (add the fixture storage driver package, the suite's second driver); fa0c50a (remove storage-sqlite and give its second driver role to the fixture driver); c639ba9 (drop the sqlite storage driver from the guides, the onboarding, and the installer); df4df08 (drop the sqlite driver from the docs-discipline and ast-doc-graph texts); afbee26 (name the fixture driver's place in the driver smoke set's residue check); e73d889 (type the help mode freeze case's environments so the typecheck passes); a265798 (map the fixture driver package to governance, whose drawer literal census reads it); ad3ff40 (keep the migrate case for a driver without store.promote over a planted driver); 712da98 (say the fixture driver keeps the corpus in the drawer and is the driver the fingerprint and the upstream behavior runs prove); e72ee1e (read the record an old consolidation fold left from planted static bytes); a871709 (plant a help hook verb so the help census never reads blind); 93efd35 (retire the consolidation fold verb, keeping old folded closers readable); 3784735 (drop the retired fold verb from the guides and say how old fold receipts read); 68b1be8 (keep the long one-line WHAT round trip through record and entry show); e8d4057 (say entry list names old fold receipts while show and closure read their verdicts); 324da1d (rename the behavior test's NUL value keys to nulbytes); 4af323b (refuse new keys whose segment Windows cannot store as a file name); 0e7012d (prove the reserved name refusal, stored reserved keys staying usable, and the move carrying them); b7faae2 (hold stored reserved runs in the single put only when its key carries one); 414483b (place the case twin and Windows clauses with the driver and list the reserved test); fa485d1 (keep every text file LF through a root .gitattributes the ignore file whitelists); 80975dd (write down the marked LF block for .gitattributes and whitelist the file in the parent workspace lists); 28090f5 (name .gitattributes in the parent workspace whitelist law and bump the package to 1.1.1); dc4f17d (pin the root LF setting, the marked block, and the .gitattributes whitelists); de1c0ca (read the .gitattributes whitelist past the index so a removed ignore line reads red); a056b7b (map the root .gitattributes and .gitignore to the governance project); 0bb54a4 (place the LF block last, scope its renormalize to the covered files, and say which stored values git commits LF); 1340a1d (run the guide's scoped renormalize in a sandbox under core.autocrlf); 9af7c73 (port the data file reader to a native Rust binary in a Cargo workspace under base/); 3746537 (place the native binary at store-data and retire the sh reader); 89749b5 (refuse rc 2 when the data reader's output refuses its answer, and end it by SIGPIPE on a broken pipe); 1c57c11 (ignore cargo's base/target/ and leave it out of the stage); 5ab26b0 (port the posix driver into the native crate, not yet placed); d649f21 (one byte join helper for the crate, the data reader's answer built only when printed); 09f9f7d (a native scan whose value cannot be read reads again from a fresh listing); 0338548 (place the native posix driver and retire the shell driver and its search engine); 1a896d1 (describe the native posix driver in the storage README and the guides); 6540188 (stage a batch's values and backups under the state lock, so a signal never leaves the stage); d5bf41f (read each folder's listing once across a batch's fold check, a scan, and a search); fb7be5a (a single put's twin pass reads the folders on its key's path, as a batch's does); f8f5bf1 (port the driver resolver into the native crate, not yet placed); 46b4a02 (name the native resolver's functions after the shell resolver's, so the documented symbols stay greppable); 559ca38 (place the native driver resolver and retire the shell resolver); 4ebc6c1 (describe the native driver resolver in the storage README and the guides); 8f4d67b (leave a signal ignored on entry out of the trapped set, as a shell does); 064e3cc (stop the handshake's driver call and its scratch file when a signal ends a staged dispatch); b9837f7 (bound the pid-less marker's grace from above, as the retired pause count did); 0062d03 (find the signal case's call in flight at the candidate copy the run actually executes); 912ebfd (port store-clear into the native crate, not yet placed); bbabb31 (port store-move and driver-behavior into the native crate, not yet placed); 3e378fd (place the native store-move, store-clear, and driver-behavior and retire the shell tools); 76c35b6 (describe the native move engine, key counter, and behavior test, and the retired key rule file); 2b7a403 (print the private tools' lines under the hold a signal's cleanup takes); e2fb11d (make every work folder write whole before a signal's cleanup removes the folder); 6581730 (refuse a behavior candidate holding a folder the test cannot list); 73aa670 (name the stack size of the native tools' threads); b1c52ed (name the native key rule where the guides still named the retired store-key.awk); 753235d (open a tool's scratch folders to their owner before removing them again, so a read only folder copied from a behavior candidate never leaves the work root); 5dc640f (sweep a placement's copy its process left before the rename); e688f4c (one byte search and one key pattern check for the whole crate); 8b27979 (census the native code's writes, drawer literals, and process launches); e28b003 (run every native storage entry with failing shells, read CRLF declarations and configuration, and flip one fixture answer); d017e17 (time the storage core in installed workspaces with a bun benchmark script); b5f2706 (record the measured native speed and describe the storage core as the native binary it is); a96f460 (read the freeze marker's path through the drawer helper, as the drawer literal census asks of every test); 1d6ebd6 (read the native code after a closing test module and flag bare fs writes, file mode changes, C writes, and path form spawns); 06cd596 (run every other form of the native storage entries under the failing shells); e6edaba (keep the posix batch's undo log in its stage and settle a dead writer's batch before the next write or data read); 1dbc01e (SIGKILL large native batches through their commit and prove the next call leaves the namespace byte equal); 3a16cba (state the posix batch's all or none guarantee across a crash of its writer); a9b588c (find a dead writer's stage on a data read without making the drawer's scratch folder); ecc6a9a (settle no dead writer's batch on a data read in help mode, since help writes nothing); 4e582fb (settle a dead writer's batch whatever spelling of the workspace root wrote it); 82c6d3a (say a rolled back batch keeps the fallback lifts it took, its keys and values as they stood); 910016e (refuse a write over a batch whose writer pid lives without the namespace lock); 2a349da (start every entry in the state its caller left it: closed descriptors, an ignored SIGPIPE, and the blocked signals); 841258f (the composer is a native entry of the binary, replacing laws/compose in place); 4b1f583 (name the composer by the binary the build places in the drawer, never by its private path); be02775 (read the standalone laws folder before the install records, as the shell composer refused in that order); ce67589 (print the composer's notes once its scratch is removed, so a broken stderr pipe ends it with no scratch left); 227e5b4 (say the start's placeholder refuses a read of stdin and a write of stdout or stderr, and that std's Command passes the parent's mask on); a1fe2fd (one reader of the workspace configuration's grammar, shared by the resolver and the engine); b2c980e (the configuration owner is native, reached through one private engine entry, config-lib keeping the driver package run alone); e5f4270 (a module named storage never adds to the storage namespace in the whole schema and the assembly); 77acf56 (the configuration is the native configuration owner's, reached through the engine's private entry); 9b9aca9 (the configuration writer makes its stage under the cleanup mutex and writes it through one descriptor, so a signal never leaves a stage behind); c687371 (a configuration write whose stage cannot land removes the stage); 9741136 (a private engine entry that is not executable refuses each caller as a missing one does); b25832e (the native write census names the configuration writer's exclusive stage and its one descriptor writes); 117ba13 (the forbid census reads the law sources, the module manifests and laws, and the shipped rhythms); dc23876 (the configuration cases pin a key holding a hash, the drawer CTX_ROOT names from another folder, and the package an install record names over its file name); e99bd89 (the package installer, uninstaller, driver run, and manifest reader are native behind the engine's private entry); 3b01c65 (each part hook carries its own module's tag and folder, every other hook none, and records, manifests, and kept origins read alike in LF and CRLF); 8a4da11 (a driver package run stops every stopped run's held group before it reads the move state); dca1a65 (the package installer, uninstaller, and driver run are the engine's private entry; a part hook's environment names its own module's tag and folder); d8c613d (the installer's failed recompose is met through a missing core law source, the composer running in process); 3b0f0b1 (a format change whose move in fails or stops after its move out passed keeps posix configured); 62ff1e7 (a stopped run whose old copy step already retired posix is finished without a second retire); 54ed497 (the package hooks, the readiness probe, and the driver hooks run with no module folder); f026d6b (the readiness probe ctx package catalog and info run carries no module tag or folder); 6ecdd0a (the durable write census's scratch floor drops by the deleted files' 147 lines alone); 8cd5902 (ctx run, the hook runner, ctx search, and the private readers answer as engine entry pieces); 68cfaeb (each point hook's identity, the bounded children's groups and guarded sweep, and the matcher against awk); 2e81844 (the engine entry's native pieces and each hook kind's environment); 0c37f01 (the computed help bound case reads its stop under a load safe ceiling); e0fdc7d (the generated matcher case reads against the one true awk alone); e48e825 (name the engine's private entry without its path, as the forbid census requires); 94561c2 (a raw passthrough into a closed pipe keeps the command's exit code and stderr, as the shell runner's cat did); 3e5ba52 (an empty hook point runs nothing, as the shell runner's point guard did); ebc11fb (a direct hook run under an exported scratch root that names no verb root of the drawer gets its own); f8cb18b (the dead root sweep leaves a noted group whose leader is gone, since it cannot be told from a reused id); c5a5c82 (the filter matcher reads the forms outside POSIX as the system awk does); 0c83081 (a malformed search answer's reason names the bad token and the unknown escape, as json.awk did); a31b0cd (the launch reach rule leans on callers only for a command its function builds or starts, never both); fdc62dc (the leaderless group fixture starts its session leader through a typed detached spawn); 9602676 (the binary answers .contexture/ctx itself: discovery, help, dispatch, and the package verbs native); 89c3403 (the engine is the native binary at .contexture/ctx, its dispatch exporting the module's installed name); 0579ca6 (the gate's modified unclaimed drawer file is the core law source, since ctx is a placed binary now); e267630 (a termination sent to ctx alone stops a feature install at its next step, its foreground hook ended, nothing left running); 6289775 (a storage tool whose answer meets a broken pipe removes its scratch before it dies by SIGPIPE); fa50795 (the installer and uninstaller take the workspace root ctx hands them); 2641358 (ctx compose runs the composer in process, so the build places no laws/compose); 8f41742 (the package help says what a signal now ends, and the sweep names an unreadable start as such); f47a874 (count a shell lock wait in polls, never in wall clock, and bound the shell fixture behavior run by its timeout alone); fa67cda (prove the engine own work starts no sh or awk, under failing shell shims and by a literal census); e9d2a37 (a module manifest, its scripts headers, the law sources, and both overlays read alike in LF and CRLF); cf92496 (the walk builds and places the native ctx, then stages it, copying no removed file); 6148cd3 (trim the native start cases that base/crates/ctx/tests/entry_state.rs duplicates); d60801a (the engine is the native binary, the composer and the installer run inside it, and a checkout builds it first); 9b92d59 (record the storage benchmark over the native engine against v0.85.0); 92bba8d (a storage tool signal cleanup keeps its hold through the exit again); 12c3b52 (ctx compose names the core law source when the laws folder is missing or cannot be entered); 9874661 (the package help says a signalled run leaves unrun only what had not started, and an uninstall past its removal still recomposes); 0c43c48 (a broken pipe under a caller's blocked SIGPIPE fails the write as the shell's did, never ends the run); 6c76a98 (ctx --version answers the Cargo workspace version in one line before any drawer read); a331bb2 (one script assembles a platform's archive from the committed tree with the binary at every placed path and records its sum); 5106c07 (from v0.86.0 install.sh downloads this platform's release archive and checks it against the release's SHA256SUMS); 1fe91a0 (skip the platform archive cases through a typed describe form on a platform no release ships); 581e481 (a release workflow building the four platform archives on a v* tag and hosted macOS and Linux test legs, pinned by a governance census); 54a5b08 (the ship breath builds ctx from the staged tree and its tag starts the release workflow, and test-scope names the hosted legs as its one exception); a55b0c4 (install, update, and the dev loop through the platform archives, the native build and release workflow, and ctx --version); 61d29a1 (the platform archive owns every entry by uid and gid 0 with no account name); 1a993e5 (a shell under Rosetta on Apple silicon picks the native arm64 archive); 607f5b4 (the staged Cargo manifest, lock, loader, and core law source name one version); fbe55a9 (the ship breath stages the lock its build rewrites to the bumped version); 8be9e32 (a tracked drawer ignores the eight placed engine paths and each member installs its own platform); eed3480 (name the engine's private entry by discovery so the forbid census reads clean); 113dd3b (bound the lock wait cases by the host's sleep granularity, never by 60 s of wall clock); and the release commit.
## [0.85.0] - 2026-11-27

MINOR: a storage driver switch becomes a package install that moves the record. Installing a driver package (`storage-sqlite`) moves every namespace the storage core's declaration listing names from posix into its driver under a write freeze, after a differential behavior test against posix, through a verified copy and a check through the newly configured driver, and unwinds whole on any failure before that check passes; uninstalling the configured driver's package moves the record back; the old copy is backed up or deleted on the human's answer, never by default. `storage.driver` is the installer's alone, drivers arrive only as packages, and a bare `ctx package install` skips them. Under it: one key and value rule at the resolver's dispatch for every driver; the storage contract trimmed to what posix does (contract 4: no change log, no ranked search); the interim fts5 driver rebuilt as `storage-sqlite`, a posix twin at storage format 6; the docs corpus rooted in the drawer at `.contexture/docs/`; a module's data kept or deleted at its uninstall on the human's answer; the posix batch and scan costing per touched folder and per run instead of per key; every encoded write and scratch write refusing a failed or short read; and a governance census holding every durable byte inside the store. docs-discipline moves to 1.12.0 and ast-doc-graph to 1.6.0; storage-sqlite 1.6.0 replaces storage-fts5 1.5.1, which leaves the catalog; git, starter-rhythms, and toolchain-filters are unchanged; the unit module moves to 0.3.0 and the store module to 1.1.0. This release breaks the storage contract, driver selection, the docs corpus place, the update order, and several refusals: Breaking names each with what an adopter does, and the update runs in the order its first item gives.

### Breaking

- The update, in this order, each install on the human's go at the act. Under posix with docs-discipline installed, first read the corpus (`.contexture/ctx docs query --index` and each doc's projection saved, `.contexture/ctx docs audit` rc 0), then move each corpus repo into the drawer by hand, the parent as the target: `test ! -e .contexture/docs/<repo>`, then `mkdir -p .contexture/docs && mv docs/<repo> .contexture/docs/` (no docs verb runs between the move and the update). Refresh the catalog from the tag (`.contexture/plugins/` without `plugins/*/tests/`, the renamed `storage-fts5` folder removed) and re-install docs-discipline 1.12.0 (`.contexture/ctx package install docs-discipline`) before the payload copy, since the new storage core refuses the old docs data file's `changes` line. Delete the `changes:` line from any data file of a workspace module of your own. Copy the payload with new modification times (`git archive <tag> base/ | tar -x -m --strip-components=1 -C <your-repo>`) and delete the two payload paths the release removes (`git diff --name-only --no-renames --diff-filter=D <live-tag> <tag> -- base/` lists `base/.contexture/modules/unit/lib/b64` and `base/.contexture/modules/unit/lib/ranked.awk`; Updating step 6). Re-install ast-doc-graph 1.6.0 (`.contexture/ctx package install ast-doc-graph`) and run `.contexture/ctx ast-doc-graph index --repo-root . --clean`. Then `.contexture/ctx compose`. Change the ignore file: a standalone repository replaces its `docs/<repo>/` line with `.contexture/docs/`, a deny-by-default workspace adds `.contexture/docs/` and the store database's three lines after `!.contexture/**`. The index and every projection then equal the saved ones and `ctx docs audit` exits 0. A payload copied before the docs-discipline update makes every docs verb refuse until the package lands; a copy keeping older modification times keeps a stale driver verdict. docs/adoption.md (Updating past the driver package lifecycle, Updating past the corpus root move) carries the whole path.
- The storage contract is contract 4: the store family is list, get, put, delete, batch, scan in that order, `search_modes` is the one `exact` object, the optional tokens are `store` and `store.promote` alone, and a driver card at contract 3 refuses rc 2 `ERR_DRIVER_PROTOCOL`; the handshake verdict a driver earned expires once the resolver is newer than it. Adopter step: a custom driver re-cards at contract 4, drops `store.changes`, and ships as a driver package (below).
- The change log is gone: `store.changes`, the `store.changelog` token, `--op` and `--head` on `store.put` and `store.delete`, the `head=` batch line, and a module data file's `changes:` field, which the storage core now refuses naming the fix (and `ctx docs check` and `gate` then stop rc 2 naming that namespace). `ctx docs changes` retires (every form refuses rc 1 as an unknown verb, and `ctx docs help` lists 17 verbs); the check and the gate read git's delta under every driver (UNTRACKED CLAIMANT and CLEAN (PROCESS-OWNED) under a store driver as under posix), and the docs-drift rhythm follows. The unit module's data file keeps its document set as seven unsearched lines and declares no search schema. Adopter step: delete the `changes:` line from a workspace module's data file before or with the payload copy.
- Ranked search is gone: `hybrid` and `trigram` leave, `ctx search --modes` prints `exact` alone, and a ranked `--mode` refuses rc 1 in `ctx search`, `ctx unit search` (in any scope), `ctx store search`, and `ctx docs search`; the module library's `store_modes --own` and the engine's ranked fallback retire. Adopter step: drop `--own` from a workspace module's `store_modes` call and any ranked `--mode` from scripts.
- One key and value rule at the resolver's dispatch, before any driver runs: segments of letters, digits, dot, underscore, and dash, each opening with a letter or digit, at most 200 bytes a segment and 512 a key, no non final segment ending with the suffix in a variable depth namespace; values at most 16 MiB; a put whose leading run of segments folds under ASCII case onto a stored key's refuses `ERR_ENTITY_EXISTS` on every driver; the storage core refuses a data file declaring an empty suffix under a `<name...>` pattern or a suffix past 48 bytes. Adopter step: a key outside the rule is never listed; on posix it reads as a refused keys leftover, which `ctx unit migrate --sweep` or `ctx store check --leftovers --sweep` moves into a backup on the human's word.
- `storage-fts5` is renamed `storage-sqlite` and its driver `fts5` renamed `sqlite` (a configuration naming `storage.driver: fts5` resolves nothing); the driver keeps no FTS5 tables, derived documents, change log, or ranked search, stores keys and values in one table at storage format 6, refuses a schema 5 database rc 2 `ERR_STORAGE_SCHEMA`, and its probe needs `sqlite3` 3.44 or later and no FTS5; the storage core's store search docs path retires. Adopter step: none.
- A driver package's manifest declares `# format: <n>`, its storage format version (refused on a feature package), recorded in the install record and printed from the manifest by `ctx package info`; a driver package carries no module part (refused). Adopter step (driver authors): declare `# format:`, bump it with every stored format change, and ship a module as its own feature package.
- A driver reaches a workspace only as a package: the resolver finds posix in the storage core and any other name at the extension root, where a driver package installs it; a driver in the workspace's custom drivers folder, under another name in the storage core, in a module's drivers folder, in the base mirror's other places, on PATH as `ctx-storage-<name>`, or named by its path now refuses `ERR_DRIVER_NOT_FOUND` (rc 1 for a path), and a driver name outside the installer's rule (letters, digits, dot, underscore, hyphen; not empty; not opening with a dot) refuses rc 1 `ERR_INVALID_ARGUMENT`. Adopter step: ship such a driver as a driver package (a manifest of kind driver) and install it by name or from its package root path.
- `ctx store config set driver` and `unset driver` refuse rc 1 naming `ctx package install` and `ctx package uninstall`; an unset lands only while the configured driver resolves nothing (a clone whose tracked configuration names a driver it has not installed reads nothing until a human installs that package by name or unsets the driver). An installed driver package's setting (`storage.database` for sqlite) refuses a change while its driver holds data, rc 2 while a move runs. Adopter step: switch drivers by installing or uninstalling the driver package; to move a database that holds records, uninstall, then install again with `--driver-config=<key>=<value>`.
- The one off overrides (`CTX_STORAGE_DRIVER`, `--driver`, `-d`) read only: a write through a driver other than the configured one refuses rc 1. Adopter step: unset `CTX_STORAGE_DRIVER` in a shell that exports it and write through the configured driver.
- A bare `ctx package install` leaves every declared driver package out, one line each. Adopter step: a fresh clone installs its driver package by name, on the human's go.
- Installing a driver package moves the record from posix into its driver and switches `storage.driver` (the overlay, the behavior test, the answered settings, the driver's `prepare` hook, the preflight, the freeze, the copy, the switch, the check, then the old copy step, the release, the driver's `finish` hook, the package's install hook, and the compose); uninstalling the configured driver's package moves it back into posix (which must list no key) and backs up or deletes the driver's own storage; a reinstall at the same format updates the files only when every namespace reads the same through the new version, and at another format moves the record out through posix and back in (an install record without a format line reads as format 0). The install refuses rc 1 while any `CTX_STORAGE_` variable is set or another driver package is installed. When the old copy holds records the run needs the human's answer, `--backup-old` or `--delete-old` (asked once at a terminal, else refused rc 1 naming both, never defaulted; an agent, whose runs under `ctx run` have no terminal, relays the question); `--driver-config=<key>=<value>` answers a driver setting. Any failure before the check unwinds the workspace byte for byte, rc 2; past the check a failed old copy step, finish, package install hook, or compose warns rc 0 naming how to finish it, so the package line is written; the engine relays a hangup, interrupt, or termination to a driver run as a termination and exits 129, 130, or 143 after its unwind; a stale move is recovered by the next driver package run, and a stopped run whose check no longer passes retires posix from a fresh scan into the stopped run's backup, kept whatever the answer. The old copy's backup lives at `.contexture/backups/move-<stamp>/`, named by its stamp alone and never deleted automatically. A driver package may ship `prepare`, `finish`, and `cleanup` hooks inside its driver part. Adopter step: install or uninstall a driver package by name on the human's go, with the old copy answer when the old copy holds records; a fresh workspace needs none; ignore or track `.contexture/backups/` as the team decides and remove old backups by hand.
- While a move holds the storage moving freeze every write refuses at once rc 2 `ERR_STORAGE_LOCKED` (storage is being moved to another driver), except the move's own: v0.84.0's `ctx unit transfer`, `ctx unit objective`, `ctx lane create --replace`, and `ctx ideas set` and the writes of `ctx unit migrate` included, while their dry runs and every read pass; help mode refuses ahead of the freeze, so a help hook's write meets the help mode line even during a move. Measured over a record of 3428 records, a `storage-sqlite` install froze writes about 3.3 minutes and its uninstall about 2.4 minutes. Adopter step: install or uninstall a driver package while no agent writes.
- A driver package install runs the storage core's differential behavior test (the driver against posix in two isolated scratch workspaces) and unwinds on differs or cannot run. Adopter step (driver authors): a driver that answers any step otherwise than posix does not install; fix the step the test names.
- The move's preflight refuses a source key outside the key rule or outside the declaration's document patterns, posix refused keys or keys outside the document rules above zero (pointing to the sweeps), a target holding any key, and a set `CTX_STORAGE_` variable. Adopter step: run the leftovers sweep on the human's word before installing a driver package.
- Uninstalling a package whose module declares data holding a key needs the human's answer, `--keep-data` or `--delete-data` (asked at a terminal, else refused rc 1 naming each namespace with its key count and both flags, never defaulted); kept data stays declared, moves with the record, is listed by `ctx package list`, returns when the same package installs again, and is deleted by name with `ctx package uninstall <name> --delete-data`; a reinstall that would leave a data carrying module's namespace undeclared (an `--as` move or a dropped module) refuses. A known gap: a third party package version that moves its module's posix storage root leaves the kept keys under the old root unlisted (the docs package guards its own root move in its install hook). Adopter step: relay the keep or delete question to the human; a package moving its own storage root guards that move in its install hook.
- The docs namespace's posix root moves from the repository's `docs/<repo>/` folders into the drawer, `.contexture/docs/<repo>/`, so the repository's `docs/` folder belongs to people; under a store driver nothing moves. The docs install hook, which v0.84.0 retired with the conventions seed, returns as a temporary guard alone: it seeds nothing and refuses an update (the installer rc 2, the overlay and its record in place) while the corpus is empty and corpus docs sit at the old place, so the same install after the move passes. Committing the corpus is a stated team choice (one team commit with `git mv`, the ignore change, the vendored catalog; each teammate reinstalls docs-discipline after pulling, and a later store driver install there is a team decision). ast-doc-graph walks the declared docs root and records it; indexing a child repository reads no docs side, with one notice; roots the storage library cannot list (a broken module data file) stop the index rc 2. Under posix the shell globs `docs/*/*.md` and `docs/<repo>/*.md` no longer match corpus files. Adopter step: the corpus move and the ignore change of the first item; then the full index; name repos instead of the globs.
- storage-sqlite reads no `CTX_STORAGE_SQLITE_PATH` (the interim fts5 driver read it): the database is the `storage.database` setting (relative to the workspace root or absolute; the legacy reads kept), else `.contexture/sessions.db`, and a set variable changes nothing. Adopter step: unset the variable and choose the database at install with `ctx package install storage-sqlite --driver-config=database=<path>`.

### Added

- The `storage-sqlite` package 1.6.0 (kind driver, driver `sqlite`, format 6): a posix twin held in one SQLite database (one `store` table of keys and values, the core key rule, the shared namespace lock, all or none batches, `exact` search alone), its scan and exact search one `sqlite3` call each with base64 encoded in one linear pass, its stdin staged under the wait builtin, and `prepare`, `finish`, and `cleanup` hooks reading the database location through the driver's own reader.
- The driver package lifecycle in the package installer and uninstaller and the engine's `--backup-old`, `--delete-old`, and `--driver-config=<key>=<value>` flags, with crash recovery, format upgrades through posix, and the move backups (the-engine-r-dlc01).
- The storage core's move engine (`store-move`: preflight, copy in bounded batches, verify by dump compare with five count instruments, check after the switch, unwind of exactly the keys it wrote, retire into a stamped backup), its key clearing helper (`store-clear`), the shared key rule file (`store-key.awk`), and the storage moving freeze at the resolver's dispatch (`move-freeze`, `move-release`, `move-state`; the drain of in flight writers).
- The storage core's differential driver behavior test (`driver-behavior`): one fixed step set through each scratch root's own resolver against posix and a candidate, answering same, differs at a named step, or cannot run.
- Module data retention: `--keep-data` and `--delete-data` on `ctx package uninstall`, the kept declaration tier the storage core's declaration reader lists, `ctx package list`'s kept lines, and delete by name.
- Governance censuses: the durable write census (`tests/governance/durable-writes.awk` with its table, holding every write of the shipped core, the packages, the installer, and the worked package to scratch or an allow listed class outside the store) with the module contract rule that every durable byte stays inside the store (modules-r-xdxq4); the encoder census (every value encoder call reads its exit code); and the special builtin guard census (every guarded scratch truncation through a non special builtin).
- `install.sh` installs every selected driver package first, read from the catalog manifest's kind, so its move needs no old copy answer, and its closing lines name the active storage driver when a driver package was installed; `tests/base/install.test.ts` proves storage-sqlite alone, after git, and before docs-discipline.

### Changed

- The resolver gates every key and value at its dispatch before any driver runs, staging a put's and a batch's stdin under the wait builtin so a signal ends the call at once.
- The posix batch reads only the folders its keys touch (a one action unit batch about 130 ms from 0 to 33510 stored keys, where it grew to 731 ms), listing them in runs below the argument limit; the posix scan reads a namespace in one pass (3.7 ms a key on the live unit record, where it took 16.6 to 19.1 ms), so a move's posix legs cost about half.
- The store's encoded writes (a record retire, a container drop) and the unit module's writes encode through the core encoder with its status read, refusing in one line rc 2 with nothing changed when the encoder fails or reads short; every scratch write of the store module, its read verbs included, reads its status, and every guarded scratch truncation keeps its refusal line under dash.
- docs-discipline 1.12.0: the docs module sends no stamps, reads git's delta under every driver, roots its corpus in the drawer, guards the root move in its install hook (which seeds nothing), and reads a path git quotes for a double quote as its bytes; ast-doc-graph 1.6.0 walks the declared docs root through the storage library and records it.
- `base/.contexture/ONBOARDING.md`, `docs/adoption.md`, `install.sh`, the storage-sqlite README, and `README.md`: a driver package installs by name and moves the record in, with no setting step; a confirmed driver package installs first; the old copy answer is relayed, never defaulted; a location is given with `--driver-config` at install; the store database is never tracked and a tracked record makes a driver install a team decision; the measured freeze window; the update order. The interactive installer's frame names SQLite storage, not search.
- The guides (`docs/the-engine.md`, `docs/adoption.md`, `base/.contexture/ONBOARDING.md`, the docs-discipline and ast-doc-graph READMEs and the graph's spec), the docs module laws (`corpus-untracked`, `harness-free`), the docs-drift rhythm, the remove verb's help, and the repository's own workspace overlay (not shipped) name the default driver posix where they said the files driver; the drawer layout lists `backups/`; Updating's payload extraction stamps new modification times (`tar -x -m`), since a driver's verdict lasts until the resolver is newer than it; the docs-discipline README's walk stages the package installer, the configuration library, and the law sources, so its sqlite half runs as written, the installer's lines shown verbatim.
- The repository's own workspace overlay (not shipped) states the installs law's scope: the live workspace, while an install inside a scratch sandbox under `.contexture/tmp/` needs no go.
- The ast-doc-graph full index, its reconcile discovery, and its delta scan prune their excluded folders instead of filtering their paths, so they never enter `node_modules`, the drawer, or a test folder.
- The update: the order of the first Breaking item; docs-discipline 1.12.0 and ast-doc-graph 1.6.0 re-installed on the human's go; storage-sqlite 1.6.0 is new and storage-fts5 1.5.1 leaves the catalog; git 1.1.0, starter-rhythms 1.1.1, and toolchain-filters 1.1.0 unchanged.


### Removed

- `base/.contexture/modules/unit/lib/b64` (the unit module encodes through the core encoder) and `base/.contexture/modules/unit/lib/ranked.awk`; the docs module's `changes` verb; the `storage-fts5` package; the change log, ranked search, and `CTX_STORAGE_SQLITE_PATH`; `install.sh`'s storage activation notice and the hand switch of `storage.driver`.

### Fixed

- A batched get or batch whose value paths pass the system's argument limit answers every item on posix, where a stored key could read as missing or the get refuse; the core encoder prints a value only when it read the file whole, so a short read refuses instead of answering part of a value.
- The store module's scratch writes under a full disk refuse with nothing changed, where declarations were stored cut short and records deleted without retiring their ids.
- `ctx docs check` and `gate` read a delta path git quotes for a double quote as its bytes.
- An unreadable folder under an excluded path (a locked scratch folder in the drawer, a `node_modules` entry) no longer ends `ctx ast-doc-graph index` rc 1 with no output.

Commits in the range: 17a20fb (enforce one key and value rule at the resolver's dispatch); 9e28622 (close two batch value cap gaps at the dispatch gate); 26de058 (trim the storage contract to what posix does (contract 4)); d970d73 (refuse a ranked unit search in any scope and correct contract 4 claims); 7adc801 (end the gate's stdin copy on a signal so an interrupted put exits at once); 3bca638 (name the bash 3.2 window left in the gate's signal staging); 13a5d8a (add the differential driver behavior test that holds a driver to posix); 8eca289 (drop the remote driver clause from the behavior test isolation requirement); 41b9d18 (rebuild the interim fts5 driver as storage-sqlite, a posix twin at storage format 6); 8c9d831 (keep the sqlite scan linear in a value's size and its search to the admitted keys); c96b7de (freeze every write but the move's own while storage is being moved); b8e85ec (drain the namespaces of the workspace the move freeze takes); 506f5d4 (test the move marker again once a put or batch has staged its stdin); 65ca73e (root the docs namespace in the drawer and walk it in the graph); 63ec363 (read the corpus paths git quotes for a double quote in the declared folder); 96d511b (keep or delete a module's data at uninstall on the human's answer); 98fd611 (keep the data answer in its own workspace and a return over kept data readable); 4754f65 (refuse a re-install moving held data's roots and name the repair of an unreadable kept declaration); 4371148 (name both answers and their outcome in the root move refusal); 22402a0 (move every namespace between two drivers with a verified copy, a check, an unwind, and a retire); 94c8361 (undo the plain re-install root move refusal); 563617f (state that a version moving its module's storage root guards its own move); 57ddf05 (keep the move preflight's per namespace answers apart from its findings); e2c924f (move the record through the driver package lifecycle); a2d4229 (stop a driver run's held step with its descendants and roll a crash during the check forward); 8014cae (keep a moved driver installed past its check, relay the engine's signals, and retire a stale old copy from a fresh scan); 20fc244 (make drivers arrive only as packages and the driver setting installer owned); 4422b16 (read a driver setting's data at its configured place and keep an extension posix folder out of the storage schema); df3bc13 (retire CTX_STORAGE_SQLITE_PATH so storage.database alone places the sqlite database); 5407c6e (read only the folders a posix batch's keys touch for its twin and delete check); bcfd5a3 (list a posix batch's folders in runs bounded below the argument limit); 428b4af (read a posix namespace in one pass for store.scan); d084a37 (refuse a short encoder read and pack a batched get in bounded runs); a3339ff (refuse a failed or short encoder read at every encoded write); 86bf4ef (read the status of every scratch write before a store write); 1836dd9 (keep every guarded scratch refusal under dash and read the store reads' scratch); ccafb8b (refuse a read's failed scratch write in one line and close the guard census gaps); 78d1adc (guard that every durable byte stays inside the store); 4b7a3a1 (close the durable write census's escapes from its scratch rule and primitive list); 59c0c5a (install driver packages first and retire the activation step across onboarding and adoption); a5d035b (name posix for the files driver and stage the docs walk's installer); b8d8701 (name posix for the files driver in the docs module laws, rhythm, seed, and overlay); 242f191 (give the conventions seed's evidence as the ctx verbs, never the docs module's script paths); c0ba165 (land the storage driver migration on v0.84.0); 78db579 (write the storage driver migration's one character split separators in the regex form); 6a6f4b3 (name the record's operations without a count); b33b2a6 (name the v0.84.0 writers the durable write census meets on the combined tree); a3899f3 (bump docs-discipline 1.12.0, ast-doc-graph 1.6.0, the unit module 0.3.0, and the store module 1.1.0); d0a82d6 (hold v0.84.0's merged tests to the guard only docs hook, the drawer corpus root, and the driver lifecycle help); da4a6b6 (regenerate the base golden after the unit and store module bumps); f1dfbd6 (plant the transfer's batch fault in the core encoder and write the store driver graph case's doc through the verbs); b83d0d0 (quote only what the guard only docs install hook prints, and say the seed retirement hook returns as that guard); 1b1e955 (pin help mode ahead of the storage moving freeze and the override rule at the resolver); 50c7c49 (prune the excluded folders so an unreadable one never stops the index); and the release commit.

## [0.84.0] - 2026-11-27

MINOR: explicit harvest verdicts on knowledge-flagged closers, the engine-owned help contract (a sole `-h` or `--help` after every verb and declared subcommand, subcommands declared as header sections, an optional `help-from` hook), record correction verbs (`ctx unit transfer`, `ctx unit objective`, `ctx lane create --replace`), the audit counting a closer target only before the closer, `ctx run` passing binary streams byte for byte and handing back the exact copy of every stream it does not shorten, `ctx docs check` flagging a glob source a deletion leaves dead, the docs conventions carried in the composed docs laws and rhythms with the install seed retired, and a governance census holding the awk split separator rule. `docs-discipline` moves MINOR to `1.11.0`, `ast-doc-graph` MINOR to `1.5.0`, and `storage-fts5` PATCH to `1.5.1`; the base unit module moves to `0.2.0` and the lane module to `1.1.0`; no other package moves.

### Breaking (shipped as MINOR)

- Closing a live `KNOWLEDGE: true` entry with `done`, `dropped`, `superseded`, or `folded` refuses rc 1 (`ERR_INVALID_ARGUMENT`, nothing written), a thread resolution on a flagged entry and a fold batch over a live flag included. Repair: land the finding with `ctx unit finding add`, then close `harvested` with `--ref` to it, or close `discarded` with the reason. An occurrence already closed reads as stored, so no existing unit turns red.
- A bare `help` word after a verb is that verb's slot value (a unit or lane named `help` works); `ctx store config help` and `ctx ast-doc-graph query help` give way to `-h` and `--help`; a word no declared subcommand section names refuses rc 1 before the verb runs.
- Module and verb headers are read from a file's leading comment block only, and a blank-led manifest text line is refused: an adopter module whose header lines sit below code goes silent or refuses until they move up.
- `transfer` and `objective` become reserved module names: a workspace or extension module so named is refused at discovery.
- A fresh `docs-discipline` install no longer seeds a workspace conventions doc, so a fresh adoption starts with an empty corpus, where `ctx docs gate`, `ctx docs audit`, and `ctx docs query --index` refuse rc 1 until a first doc lands. An existing doc keeps working, and an adopter may drop from it the rules the composed docs laws now carry.
- `ctx docs check` can fail a deleting change: a glob source the deletion leaves matching no file reads one `DEAD SOURCE` line per doc and glob.
- `ctx run`: descriptors 3 to 8 belong to the runner; an explicit `--filter` no longer sees a binary stream; with stdin closed it exits 1 instead of hanging.

### Added

- `ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]`: moves open tasks, findings, and open journal entries from one unit to another in one write, both unit locks taken in bytewise name order, all or none. Open entries are copied into the target with a REF to the original and no closers; the source gains one pointer entry that closes the originals `superseded`; refs to the moved tasks and findings are forwarded in place in both units and referrers in other active units are listed; closed history and lanes stay in the source. A split is `ctx unit bootstrap` then `ctx unit transfer`. The pointer's closers are written by the transfer itself, so the harvest verdict rule exempts them while each moved copy keeps its flag live and carries the harvest. Refusals: a CLOSED unit, a closed entry, a DONE task, a finding in a supersession chain, a collision in the target, and a legacy duplicate entry slug.
- `ctx unit objective <unit> "<objective>"`: rewords an ACTIVE unit's objective with a journal receipt of the old and new wording in one write.
- `ctx lane create --replace`: rewrites an unstarted lane's recipe whole from the same flags, every create check rerun; a started lane refuses `ERR_INVALID_TRANSITION`.
- Closer verdicts `harvested` (with a REF of the form `unit#<unit>/finding/<NAME>`) and `discarded`.
- The help contract: the engine answers a sole `-h` or `--help` directly after any verb or declared subcommand with the bytes `ctx <module> help <verb> [<sub>]` prints, the verb never running; verbs declare subcommands as `# subcommand:` header sections the engine renders, answers, and checks before the verb runs; a verb may declare `# help-from: code`, run once in a help mode where the storage resolver refuses every write, bounded by a 5 s wall clock, its output appended below the header table. `ctx help`, `ctx <module> help [<verb> [<sub>]]`, `ctx config help`, and `ctx package help` stay.
- `ctx docs check` flags a glob source that a deletion leaves matching no file, judged per repository against git's non-ignored working tree and scoped to the delta; `ctx docs gate --drift` skips it with a notice (`docs-discipline` `1.11.0`).
- Governance censuses for the awk split separator rule (no one-character string separator but a single space or a newline) and for verb help (no verb script carries a help arm).
- The workspace's own ideas module (not shipped): `ctx ideas set <id>`, the free edit of any field of any idea with `ctx store set`'s flag grammar.

### Changed

- `ctx run` captures stdout to an anonymous scratch file in both forms: a NUL in the first 8000 bytes passes the stream byte for byte past every filter and `--stats` prints `[ctx: binary stream passed through unchanged]`; every stream the runner does not shorten comes back as the exact copy (no added final newline, trailing newlines kept); with no writable scratch the piped form warns and passes stdin through uncompacted, rc 0. Small runs pay a fixed per-call cost of about 9 ms wrapped and 16 ms piped while large and binary streams get faster.
- The docs module's output rules (greppable evidence, fixed pitfalls, exact section references) ride its composed laws, and the authoring and drift procedures ride the `docs-authoring` and `docs-drift` rhythms; the docs install hook is removed and the former seed lives in the plugin's test sample.
- Every one-character awk split separator moved to its regex form, preventive with no behavior change, since BWK awk also splits a one-character string separator at newlines.
- `ONBOARDING.md` and `docs/adoption.md` run the adoption's docs gate once the corpus holds a doc, and the adoption guide's Updating path names the retired seed and the eight docs rules an adopter may drop from its conventions doc.
- The record's operation count leaves every prose surface: the unit module summary and laws, core `@layout`, the guides, the storage READMEs, and `ONBOARDING.md`.
- Unit laws: `@journal` liveness and markings, `@refresh` 5, and `@close` name the harvested and discarded verdicts, with the transfer pointer as the one exemption; the period end audit step lists every failing class; `@record` names `ctx unit transfer` among the backlog, journal, and knowledge writers; `tests/laws/fixtures/base-only.golden` regenerated.
- The update: a base apply (`base/`, no payload path removed), `ctx compose`, and on the human's go a re-install of `docs-discipline` (`1.11.0`) and `ast-doc-graph` (`1.5.0`), and of `storage-fts5` (`1.5.1`) where installed.

### Fixed

- `ctx run` no longer alters a non-text stream: a tar keeps its NUL bytes, and a tar.gz no longer comes back empty with rc 2 under a UTF-8 locale, since the runner's own strip and notice scan run under `LC_ALL=C` while filters keep the caller's locale; the 40-line sample's broken-pipe line no longer reaches stderr.
- `ctx unit audit` counts a closer target only when an entry before the closer holds it, so a back-dated entry minted to quiet a dangling closer, and a self closer, read `DANGLING CLOSER`.
- The help hook stops on a 5 s wall clock, `ctx unit fold` looks its unit up before reading stdin, a declared subcommand is checked on the `--diagnose` route too, `ctx unit objective` takes a bare `help` as the unit, and the dead glob listing is bounded at each repository folder.
- The transfer pointer lands in a source whose journal is absent, and a transfer selection reaching a legacy duplicate entry slug refuses `ERR_INVALID_TRANSITION`.

Commits in the range: 828be5e (explicit harvest verdicts on knowledge-flagged closers); b42dea0 (the dead glob source check); f902ad0 (the docs conventions in the composed laws and rhythms, the install seed retired); 037dacd (the awk split census and the regex form sweep); 6986aab (`ctx unit objective`); 83e59d4 (the dead glob listing bounded at each repository folder); e918a4a (the code only drift failure mode, the when-present law readings, the rule help example); d0bbdd5 (the split census octal escape plants); ea85998 (a bare help as the objective unit, its rc 2 named); 4917565 (a sole `-h` or `--help` after every verb from its header or help hook); aa291f7 (subcommands declared as header sections); bb6b079 (the help hook's 5 s wall clock, the fold lookup before stdin); 4eeb88a (the declared subcommand on the `--diagnose` route, the blank-led manifest line refused); 3a0546b (the help census plant count); 7e306f1 (`docs-discipline` 1.11.0, `ast-doc-graph` 1.5.0, `storage-fts5` 1.5.1); fa6271e (`ctx run` binary passthrough and exact copy); d689fcc (`ctx ideas set`, not shipped); 74423ca (`ctx lane create --replace`); 596da6a (the audit's closer order); 3c7e0f3 (`ctx unit transfer`); cf5f029 (the transfer pointer in a source with no journal); 2369505 (a legacy duplicate slug selected once, superseded by the next commit); 124935a (a transfer reaching a legacy duplicate slug refused); 5abb09a (transfer help through the engine help contract); 181787a (the transfer and lane replace texts count free); eaaf06c (the transfer pointer's harvest exemption); 5a1446e (the transfer rows split on a tab regex); eadc63f (the transfer pointer as the harvest rule's exemption in the unit laws); 3bb3818 (`ctx unit transfer` among the unit laws' writers); 60e6011 (an installer case proving a docs-discipline install seeds no corpus doc); 30bf0ac (the adoption's docs gate once the corpus holds a doc, the retired seed in the Updating path); 440684d (the guides naming transfer among the writers, the twenty-two unit verbs, and the runner's closed stdin exit); and the release commit.

## [0.83.0] - 2026-11-22

MINOR: first-class `ctx config` assembly, per-owner config mutation verbs (`ctx store config`, `ctx search config`), module and driver config schema files, locked internal config library (`config-lib`), unified `.contexture/config` readers, and clean separation of `.contexture/config` out of `@boot` and `@layout`. Every module and storage driver can now declare a plain `config` schema alongside its files (validated across `string`, `integer`, `boolean`, and `path` with optional constraints, defaults, and `--as` alias scoping), while `ctx config load`, `get`, and `schema` serve read-only assembly and each owner mutates its own namespace through one shared locked atomic writer. `@boot` now loads workspace settings via `.contexture/ctx config load` instead of reading `.contexture/config` directly, `ctx unit diagnose` reports `source: config`, and governance surface-leak checks guard `.contexture/config`, `.contexture/storage.conf`, and `config.lock`. `storage-fts5` bumps MINOR to `1.5.0` (adding its `database` schema without leaking a default DB path and unifying its config reader onto `config-lib`); no other package moves.

### Added

- Internal POSIX `sh` and `awk` configuration library `base/.contexture/config-lib` and core storage schema `base/.contexture/storage/config`: unified `:` and `=` reader (exact key match, horizontal whitespace trimming, single/double quote unquoting, unquoted inline `#` stripping, first non-empty wins, UTF-8/NUL validation), subshell-isolated locked atomic writer under `.contexture/tmp/locks/config.lock` preserving unrelated lines byte for byte, schema parser and value validator (`string [one-of]`, `integer [min] [max]`, `boolean`, `path`, `optional|required`, `default`, 2-space description), core `storage` and `search` plus driver and `--as`-aware module schema discovery, and shared `config_owner_verb` helper.
- Engine builtin `ctx config` (`load [--module=<ns>] [--json]`, `get <ns>.<key>`, `schema [<ns>] [--json]`, `help [<verb>]`) reserved in `is_reserved` and dispatched pre-discovery; excludes `package.*` from `load`, refuses `ctx config set`/`unset` and `ctx config get package.<name>` with redirects to the owning verbs, and warns without failing on undeclared keys or legacy configuration files.
- Owner config verbs `ctx store config` (`load`, `get`, `set`, `unset`, `schema` over `driver` and installed driver keys, validating drivers via Contract 3 handshake before writing and printing a non-blocking migration notice when the active driver changes) and `ctx search config` (`load`, `get`, `set`, `unset`, `schema` over `search.timeout`).
- Driver config schema in `plugins/storage-fts5` (`1.5.0`): declares `database: optional path` without leaking a default database path on agent-facing schema outputs.
- Onboarding and installer integration: `base/.contexture/ONBOARDING.md` (`@modules`, `@configure`, `@verify`) now inspects configuration via `ctx config load`/`schema` and applies settings through owner verbs (`ctx store config set driver fts5`, `ctx search config`); `install.sh` prints a `storage-fts5 installed: activate with .contexture/ctx store config set driver fts5` notice when `storage-fts5` is installed.
- Ship-gate enforcement in `AGENTS.workspace.md` and `tests/governance/ship-gate.test.ts` requiring onboarding and installer verification alongside `docs-sync` and `ship breath`.

### Changed

- `base/.contexture/laws/core.md` (`@layout`, `@boot` step 1) and `base/.contexture/ONBOARDING.md`: replaced direct `.contexture/config` path instructions with `.contexture/ctx config load` and workspace configuration phrasing; regenerated `tests/laws/fixtures/base-only.golden`.
- Unified `.contexture/config` readers and writers onto `config-lib` across `ctx` (`search_timeout`, `pkg_decl_write`), `driver-resolver` (eliminating wildcard `storage.driver.*` matches while keeping `.contexture/storage.conf` transitional fallback), `ctx unit diagnose` (fixing last-match and unstripped-quotes bugs and changing `driver_source` from `config (.contexture/config)` to `config`), and `plugins/storage-fts5` (`driver` `read_conf_db`, preserving relative resolution and fallback).
- Hardened governance census and tests (`tests/support/drawer.ts`, `tests/governance/surface-leaks.test.ts`, `tests/governance/drawer-literals.test.ts`, `tests/governance/payload-table.test.ts`, `tests/support/areas.ts`), plus full guide sync (`README.md`, `docs/the-engine.md`, `docs/modules.md`, `docs/adoption.md`, `docs/plugins.md`, `base/.contexture/storage/README.md`, `plugins/storage-fts5/README.md`) and unit/integration suites (`tests/engine/config-lib.test.ts`, `tests/engine/config.test.ts`, `tests/store-module/config.test.ts`, `tests/drivers/resolver.test.ts`, `tests/unit-verbs/diagnose.test.ts`, `tests/unit-verbs/verb-output.test.ts`, `tests/base/install.test.ts`, `plugins/storage-fts5/tests/fts5-schema.test.ts`).
- The update: a base apply (`base/`), `ctx compose`, and on the human's go re-install `storage-fts5` (`1.5.0`) if installed; no other catalog package moves.

Commits in the range: 8cac17a (add internal config-lib, core storage schema, and unit tests); da31dd7 (wire ctx config, ctx search config, ctx store config, and locked package writer); db9cee2 (unify config readers across resolver, diagnose, and storage-fts5 1.5.0); 9069c57 (switch boot to ctx config load, guard .contexture/config leaks, and sync guides); 548a00b (harden config-lib, ctx, fts5 driver, and review test findings); 2e1678e (harden config leak guards, areas fan-out, and guide accuracy); 7369426 (wire ctx config verbs into onboarding, install.sh, and adoption guide); f07f37e (require onboarding and installer checks in ship breath); and the release commit.

## [0.82.1] - 2026-11-22

PATCH: onboarding confirmation, rhythm migration, and verify ordering tightenings, plus drawer-layout guide clarifications. `base/.contexture/ONBOARDING.md` and `docs/adoption.md` close three field-tested onboarding edges (`@propose` active question tool or explicit confirmation ask with `--thread` and `--closes`, `@configure` migration extracting discovered multi-step workflows into `.contexture/rhythms/<name>.md` rather than `@append @laws` without contradicting base laws or widening confirmed exceptions, and `@verify` forbidding a self-referential `verify-and-close` task while keeping all record writes strictly before `ctx unit load` and `git status`/`git diff` before `ctx unit close`). `docs/adoption.md`, `docs/modules.md`, and `docs/the-engine.md` also clarify the store root and workspace-added module data root in the drawer layout. No catalog package version moves.

### Changed

- `base/.contexture/ONBOARDING.md` and `docs/adoption.md`: tightened `@propose` (pre-pause `--thread` closed with `--closes` on verdict; active question tool with multi-select for independent choices or explicit choice and go/confirm prompt at the end of chat in both `guided` and `familiar` modes; workflows and base-law conflicts surfaced in choices), `@configure` migration (extract discovered multi-step workflows and checklists into `.contexture/rhythms/<name>.md` per `@rhythms#placement`, never into `@append @laws`, and never append contradicting rules or widen confirmed exceptions), and `@verify` (forbid a self-referential `verify-and-close` backlog task, finish all execution tasks, durable findings, and the closing event strictly before `ctx unit load` and `ctx unit audit` with zero post-load record writes, and run `git status` and `git diff` before `ctx unit close`).
- `docs/adoption.md`, `docs/modules.md`, and `docs/the-engine.md`: named the store root and a workspace-added module's data root in the drawer layout, and explained why the ideas example's root sits inside the drawer.
- The update: a base apply (`base/`) and `ctx compose`; no catalog package moves.

Commits in the range: 7412b4b (drawer layout guides for store root and workspace-added module data root); 4c120ef (tighten ONBOARDING.md and docs/adoption.md prompt, rhythm migration, and verify ordering edges); and the release commit.

## [0.82.0] - 2026-11-21

MINOR: audience-aware onboarding (`guided` and `familiar` modes), interactive installer pre-write framing and confirmation, unambiguous `ctx package info` output, and clean `ctx docs gate` behavior on adopting workspaces that track `.contexture/`. `base/.contexture/ONBOARDING.md` collapses proposal review to one smooth confirmation pause with plain-English `guided` mode (default, hiding internal plumbing and ending with a concise orientation, workspace-tailored starter prompt, and optional Q&A tour) alongside `familiar` mode (skipping tutorial text and ending with a terse verification receipt), while `README.md` provides separate Guided and Fast copy-paste prompts with heading explanations. Interactive `install.sh` previews what will be added and asks `Proceed? [Y/n]` before writing any file, frames core versus optional plugins ahead of `ctx package catalog`, and prints Guided and Fast next steps on completion. `docs-discipline` moves to 1.10.1 (excluding unclaimed `.contexture/` paths in `docs-check.awk` and narrowing seeded `conventions.md` `sources` to `[AGENTS.workspace.md]`); no other package moves.

### Added

- `base/.contexture/ONBOARDING.md` `@modes` (`guided` default and `familiar`), plus mode-aware `@close` output (`guided` 10 to 15 line orientation, workspace-tailored starter prompt, and optional Q&A tour offer versus `familiar` 3-line verification receipt).
- Interactive `install.sh` pre-write 3-line summary and `Proceed? [Y/n]` prompt before creating directories or downloading archives (zero writes on decline or EOF, skipped in `--non-interactive`, `--plugins`, `--dry-run`, and headless runs), 2-line core versus optional plugins framing ahead of `ctx package catalog`, and closing next-steps block naming Guided and Fast onboarding prompts, fresh-chat `boot`, and `.contexture/ctx package catalog`.
- `README.md` Quickstart audience-labeled **Guided (new to contexture)** and **Fast (already familiar with contexture)** prompts with heading explanations.
- Tracked-`.contexture/` unit and integration regression tests in `plugins/docs-discipline/tests/unit/check-engine.test.ts` and `plugins/docs-discipline/tests/integration/gate.test.ts`, plus `Proceed? [Y/n]` decline/EOF/bypass tests in `tests/base/install.test.ts` and sibling-prefix/trailing-slash/multi-part JSON tests in `tests/packages/catalog-and-info.test.ts`.

### Changed

- `base/.contexture/ONBOARDING.md` collapses `@propose` to a single confirmation pause, verifies `.contexture/ctx` executability first and wraps shell examples with `.contexture/ctx run`, checks `.contexture/tmp/AGENTS.loader.md` existence before reading, pauses legacy turn-end workspace file rules until confirmation, warns against permanent `--ref` pointers to ephemeral `.contexture/tmp/proposal.md` and `.contexture/ONBOARDING.md`, recommends multi-select for independent candidate plugins, adds `docs/workspace/` gitignore guidance when `docs-discipline` is installed under the files driver, and enforces `@verify` re-read plus `ctx docs gate` before `ctx unit close`; `docs/adoption.md` updated to match.
- `ctx package info` text output prints `root: <workspace-relative-or-external-path>` and `parts (under .contexture/extensions/): <type>: <path>` (leak-checked, `--json` unchanged).
- `plugins/starter-rhythms/README.md`, `plugins/toolchain-filters/README.md`, and `plugins/docs-discipline/README.md` aligned to `.contexture/plugins/` retention and `docs/workspace/` gitignore posture under the files driver.
- The update: a base apply (`base/`), `ctx compose`, and on the human's go re-install `docs-discipline` for 1.10.1; no other package moves.

### Fixed

- `docs-discipline` (`1.10.1` lockstep): `docs-check.awk` `is_governed` now excludes unclaimed `.contexture/` paths while keeping explicitly claimed `.contexture/` modules and nested non-root `.contexture/` trees governed, and seeded `conventions.md` narrows `sources` to `[AGENTS.workspace.md]`, fixing false uncovered-file failures in fresh adopting repositories tracking `.contexture/`.
- `install.sh` keeps fd 3 open cleanly across pre-write confirmation and plugin selection (closing `3<&-` in `run_ctx` and inside `cleanup()` on early exit/error/signal paths).
- `base/.contexture/ctx` `package_info` matches `root` before prefix stripping and guards empty `pi_dir_prefix` so `/` workspace roots resolve to `.`.

Commits in the range: ab0d0ad (docs-discipline unclaimed drawer exclusion, seeded conventions narrowing, README alignment, 1.10.1); f5f4aa8 (ctx package info root and extension-relative parts, stale starter-rhythms and toolchain-filters READMEs); 6a8746a (interactive install.sh pre-write summary, core-vs-plugins framing, Guided/Fast next steps, fd-3 hardening); e2b5a60 (ONBOARDING.md guided and familiar modes, single-pause proposal, mechanical fixes, docs/adoption.md sync, README.md audience prompts); and the release commit.

## [0.81.0] - 2026-11-21

MINOR: first-class plugin catalog tooling and hooks, a git-agnostic fresh-workspace installer, aligned agentic onboarding, and a lean `README.md`. The `ctx package` surface gains catalog inspection (`ctx package catalog` and `ctx package info`) over `.contexture/plugins/` ahead of `./plugins/`, optional descriptive manifest fields (`# category:`, `# pitch:`, `# when:`, `# needs:`, `# tags:`, `# description:`), and strictly non-interactive package-level lifecycle hooks (`hooks/probe`, `hooks/install`, `hooks/uninstall`, with `hooks/uninstall` stashed in the install record area so uninstall works even without the catalog folder). Five catalog packages add read-only host readiness probes and bump MINOR (`docs-discipline` 1.10.0, `storage-fts5` 1.4.0, `ast-doc-graph` 1.4.0, `toolchain-filters` 1.1.0, `git` 1.1.0); `starter-rhythms` stays at 1.1.1 as the probe-less ready default. Root `install.sh` provides a zero-dependency POSIX `/bin/sh` fresh-workspace installer (interactive `/dev/tty` selection or programmatic flags, 3-tier non-git tag resolution, `.contexture/tmp/` staging, pre-existing `AGENTS.md` preservation), `base/.contexture/ONBOARDING.md` aligns cleanly to pre-staged and git-optional workspaces, and `README.md` is reworked into a lean landing page with a single-prompt agent Quickstart and one-line manual install.

### Added

- `ctx package catalog [--names] [--no-probe] [--json]` and `ctx package info <package> [--no-probe] [--json]`: read-only catalog inspection reporting package metadata, install and declaration status, and live read-only host readiness probes.
- Optional validated package manifest metadata fields in `ctx _package`: `# category:`, `# pitch:`, `# when:`, `# needs:` (preserving `# requires:` as reserved and refused), `# tags:`, and last-in-file `# description:`, populated across all six catalog plugins while remaining backward-compatible with minimal manifests.
- Package-level non-interactive lifecycle hooks at `plugins/<name>/hooks/{probe,install,uninstall}` (stdin redirected from `/dev/null`, probe exit codes `0` ready, `1` unmet, `3` partial, other error; absent `hooks/probe` defaults to ready; `hooks/uninstall` stashed at `.contexture/extensions/.state/<package>.uninstall` with atomic rollback and LIFO uninstall execution).
- Read-only `hooks/probe` scripts across five catalog plugins: `docs-discipline` (1.10.0, module lockstep), `storage-fts5` (1.4.0), `ast-doc-graph` (1.4.0, module kept versionless), `toolchain-filters` (1.1.0), and `git` (1.1.0, module lockstep).
- Root `install.sh`: git-agnostic, fresh-install-only POSIX `/bin/sh` installer with 3-tier non-git GitHub tag resolution, `.contexture/tmp/` staging with trap cleanup, `.contexture/plugins/` catalog placement (stripping upstream `tests/`), pre-existing non-contexture `AGENTS.md` preservation (staging the loader at `.contexture/tmp/AGENTS.loader.md`), `ctx compose`, interactive `/dev/tty` plugin selection delegating to `ctx package catalog`, `info`, and `install`, and programmatic `--non-interactive`, `--plugins`, `--tag`, `--from`, `--dir`, `--dry-run`, and `--help` flags.
- Hermetic test coverage: `tests/packages/catalog-and-info.test.ts` and the 13-case `tests/base/install.test.ts`, plus governance coverage for `install.sh` and `plugins/*/hooks/` in `forbid.test.ts`, `awk-census.test.ts`, `plugin-versions.test.ts`, `surface-leaks.test.ts`, `payload-table.test.ts`, `areas.test.ts`, and `tests/support/areas.ts`.

### Changed

- Bare package catalog resolution in `base/.contexture/ctx` (and direct `package-install` / `package-uninstall` fallback) checks `.contexture/plugins/<name>` first and falls back to `./plugins/<name>`, keeping adopting workspace roots free of `./plugins/` collisions; the payload compare filter drops `Only in .contexture: plugins` beside workspace-owned drawer folders.
- `base/.contexture/laws/core.md` `@layout` now lists `ctx package install|uninstall|list|catalog|info` (with `tests/laws/fixtures/base-only.golden` regenerated).
- `base/.contexture/ONBOARDING.md` is now git-optional and pre-staged-aware in `@isolate`, uses live `ctx package catalog` and `ctx package list` in `@assess`, drops the circular `git archive` and incomplete `chmod` step in `@configure` (replacing it with staged payload verification and swapping `.contexture/tmp/AGENTS.loader.md` after rule migration), and reminds the adopter to open a fresh session at `@verify` and `@close`.
- `README.md` reworked into a lean landing page with a one-prompt agent Quickstart, one-line manual `install.sh` command, `## Updating` directly after `## Quickstart`, a compact `## Core model`, exact five builtins and six catalog plugins, and updated guide links; `docs/adoption.md`, `docs/plugins.md`, `docs/the-engine.md`, and `docs/modules.md` updated in the same change.
- The update: a base apply (`base/`), `ctx compose`, and on the human's go re-install any installed packages whose catalog versions moved (`docs-discipline` 1.10.0, `storage-fts5` 1.4.0, `ast-doc-graph` 1.4.0, `toolchain-filters` 1.1.0, `git` 1.1.0); `starter-rhythms` stays at 1.1.1.

Commits in the range: the release commit.

## [0.80.0] - 2026-11-15

MINOR: every keyed corpus entry gets its own address. An entry of the agent-facing corpus keyed by several words (a dependency target, a system map component, an operations step, an edge) is now its own search row and its own `ctx docs get` read, under a percent-encoded key segment (`docs#workspace/system-map/components/store%20module`), and every read line a search row prints runs pasted into a shell as printed; the header entity's get prints every line it owns. docs-discipline moves to 1.9.0. Beside it: the payload compare drops the store and backups folders and every scratch folder, the record migration's residual tally counts a kept colon REF under its real class, the write check and the address forward share one inside-the-workspace check, and the test suite's load races give way to readiness signals.

### Breaking

- `ctx docs search --type=doc` no longer answers a match inside an entry keyed by several words: such an entry is now its own entity of type entry (in this repository's corpus 40 entries moved: 19 dependencies, 10 system map components, 9 operations steps, 2 edges). Adopter step: re-install the package (`ctx package install docs-discipline`) and filter such matches with `--type=entry`, or with no `--type`.
- A docs key is read as `ctx docs entry` reads it: the leading blanks dropped and the outer quotes removed, every other byte kept (a backslash is a byte, never an escape, and trailing blanks after an unquoted value stay), so two keys differing by a backslash are two entities and the address a row prints answers `ctx docs query --entry` and `ctx docs entry`. A 1.8.0 address of a key holding a backslash, or of an unquoted key with trailing blanks or a leading tab, no longer answers, and a key holding a percent sign now answers only as `%25`. Adopter step: none for a key made of letters, digits, and `- _ . / : , + @`, whose address is unchanged (every address this repository's corpus answered before still answers); a stored ref to another key is rewritten to the address its search row prints.

### Added

- `ctx docs search` and `ctx docs get`: every corpus entry keyed by a value that is no single token (a key holding a blank, a tab, a double quote, or a control byte) is its own entity of type entry, addressed `docs#<repo>/<slug>/<block>/<encoded key>`, with its own row and snippet, and `ctx docs get` on its read prints it whole.
- `ctx docs query --entry` and `ctx docs entry` take a key in the encoded form a search row prints beside its natural form; a key one entry carries as written and another in its encoded form refuses rc 1 naming `#N`.
- A REF naming an encoded docs address passes the write time check through `ctx docs get`, and a missing encoded key refuses rc 1 `ERR_ENTITY_NOT_FOUND`.

### Changed

- The key segment of a docs address is percent encoded: every ASCII byte outside letters, digits, and `- _ . / : , + @` is written `%XX` in uppercase hex and every other byte is kept, so every address is one token and every read a search row prints runs pasted into a POSIX shell unquoted. A one token key holding another byte (a data_flow key `a>b`) now prints under its encoded address (`data_flow/a%3Eb`), and `get` still answers its old spelling, so a stored reference keeps resolving.
- `ctx docs get <repo>/<slug>/header` prints every line the header entity owns in file order (the header block, then a keyless or legacy entry, a map block other than a rule, a line between entries; a bare block marker only above a line of its own block), no longer the header block alone, so a header row's read shows its match.
- The payload compare (`docs/adoption.md`, Payload classes and syncing, and the operations doc) runs `diff -rq -x tmp` and drops `store` (the store module's records) and `backups` (the stamped backups a leftovers sweep keeps) beside the record roots, rhythms, and tmp: an ignored scratch folder in the checkout no longer floods it, and a tag tree extracted into scratch still prints every line, no release having ever shipped either name or a `tmp` component. The guide names the `-x` requirement (busybox diff refuses the option, and the pipeline then reads like a clean compare) and a module's data folder at the drawer's top (such as `ideas`) as the workspace's own; the engine guide's live workspace class row now carries the adoption guide's cell word for word.
- The write check and the address forward's `file#` new prefix check share one verb library helper for whether a path lies inside the workspace; the behavior and every message are unchanged.
- Tests: the search.timeout stop case, the docs write race's signal release case, and the sweep stop cases of the leftovers nudge and `ctx unit migrate --sweep` signal only once a readiness mark shows the state they need (a new shared `sweepGate` holds a sweep between two batches with work left; the docs barrier plant marks a writer holding the library lock); the docs write cases under a live lock holder run under a raised ceiling; the unit-verbs area shares its nothing-landed picture per seed and its planned fold units per shape (about 141 s to about 132 s on the release host, every assertion kept); `tests/README.md` names the helper, the two signalling rules, the launch signal default, and when the shimmed lock wait figure holds.
- The update: a base apply (the unit module's verb library, migrate verb, and README; the loader and core headers) and `ctx compose`, then `ctx package install docs-discipline` for 1.9.0; no other package moves.

### Fixed

- `ctx unit migrate`'s residual scan tally matches a residual token to its census row with trailing colons stripped on both sides, so a REF kept with its colon (an address forward whose target does not answer, such as `REF store#memos/x: a note`) tallies under its census class instead of not in the census.

Commits in the range: 0f81bec (the payload compare's drop list and scratch exclusion); 3fc2e97 (the encoded docs entity addresses, the header get, the encoded alias, docs-discipline 1.9.0); 033bb2a and bdf6fd3 (the unit-verbs area's shared pictures and fold units); ee22651, eee6dec, c267291, a8d19f5, and a9516db (the load race cases and the live holder ceiling); cba0b5a (the residual tally's trailing colons); c4c2301 (the shared inside check); 1d065c1 (the test support guide); cf17675 (the v0.80.0 stamps and the regenerated golden); and the release commit.

## [0.79.0] - 2026-11-15

MINOR: the store, and the foundation under it. The new builtin `store` module keeps generic data with no module of its own: a container is declared as one record of the builtin `containers` container (a one-line description, a minting, and field lines), and its records are written through `ctx store` (get, list, put, set, delete, check, and search), each write checked against the declaration by the storage layer's field validator under the library lock; the store stores and finds data and promises no freshness, accuracy, or injection. A module now declares its own containers the same way, as field lines in its data file, and gets the same checked writes from the module library, so it writes only the rules a declaration cannot carry; its namespace is its installed name, derived by the library from its caller, so it reaches only its own data and another module's only through that module's verbs. Around the store: one shared search and get (`ctx search` fans out over every module that carries a search verb; `ctx unit get`, `ctx docs get`, and `ctx store get` read one entity by the path after its address's hash; `ctx unit search`, `ctx docs search`, and `ctx store search` answer one row shape); one full address shape for every record ref, `<owner>#<path>`, checked through its owner's get at write, existing records rewritten by `ctx unit migrate`; packages declared in the workspace configuration, with install aliases and `ctx package list`; a batched `store.get`; the leftovers probe and sweep, the once a day nudge of `ctx unit list`, and the `sweep-consent` law; and the storage layer wording, so `store` always means the module. docs-discipline moves to 1.8.0 and storage-fts5 to 1.3.0; every other package is unchanged. This release breaks the record's ref grammar, `ctx unit search`, `ctx unit resolve`, `ctx docs query --search`, the module data file, the module library's call signatures, and the driver card: Breaking names each with what an adopter does, and the adoption runs in one breath (the first Breaking item).

### Breaking

- The adoption, in one breath on the human's go at the act: apply the base payload and delete the three paths the release removes (Updating step 6 lists them: `base/.contexture/modules/unit/lib/json.awk`, `base/.contexture/modules/unit/lib/store-json.awk`, and `base/.contexture/modules/unit/scripts/resolve`); re-install storage-fts5 1.3.0 when the drawer runs the fts5 driver (the resolver refuses the old card's bare mode list) and docs-discipline 1.8.0 when it is installed (the 1.7.0 verbs pass a namespace the new library no longer takes, and 1.8.0 needs the new library's lock), each after the base apply; then `.contexture/ctx compose`. An fts5 store re-derives the unit namespace's search documents once, since its schema signature no longer hashes a modes line and the unit state leaves the search schema. Every other installed package keeps its payload; a re-install writes its declaration line (below). Then read the record migration's census with `ctx unit migrate --dry-run --all`, which takes no lock and writes nothing, and run `ctx unit migrate --all` when the human chooses (the full address items below). A workspace module of your own drops its data file's `namespace:` and `modes:` lines and the namespace argument of its store calls (the module items below).
- Full address refs: every REF and REFS value a write lands is one full address, `<owner>#<path>`, the owner the text before the first hash: `unit#<unit>/entry/<slug>`, `unit#<unit>/task/<slug>`, `unit#<unit>/finding/<NAME>`, `unit#<unit>/lane/<lane>/<recipe|journal|report>`, `unit#<unit>/lane/<lane>/<recipe|report>/<SECTION>`, `unit#<unit>/lane/<lane>/journal/<slug>`, `store#<container>/<id>`, `docs#<repo>/<slug>/<id>`, or the core's own owner `file#<path>[#<symbol>]`. A short form (`journal#`, `knowledge#`, `backlog#`, `lane#`, `task#`, `finding#`, `entry#`, and their `.md` spellings), the legacy `lanes/` form, or a bare whole path refuses rc 1 naming its full address; each target is checked through its owner's `ctx <owner> get` before any lock (`file#` by the core: a path inside the workspace must exist, one outside it is checked by its shape alone, and the symbol never), a missing target or an owner not installed refusing rc 1 `ERR_ENTITY_NOT_FOUND`, and a ref path starting with a dash refusing before any get. `ctx lane create --task` and `--decision` take `unit#<unit>/task/<slug>` and `unit#<unit>/entry/<slug>`, each looked up. Records written before keep their old forms until migrated, and `ctx unit load` warns once while a unit's REF or REFS values hold one: `WARNING: unit <unit> holds <n> refs in an old form; ctx unit migrate <unit> rewrites them`. Overlays, rhythms, notes, and scripts that write refs move to the full forms; the unit laws' `@record` references clause and `@backlog` REFS clause and the core `@subagents` brief step now name them.
- `ctx unit migrate` is the record's migrations: for each named unit, or with `--all` every unit the storage layer holds, closed units included, each under its unit lock, the root move as before, then the pointer rewrite: every pointer token of every field (REF and REFS values, entry WHAT, finding SUMMARY, the task text fields, the unit objective, lane recipes, journals, and reports) becomes its full address, a form change and never a meaning change. A REF or REFS value keeps only a full address: the prose beside a pointer, and any value no rule rewrites (a placeholder, a law pointer, a URL, a completion receipt), moves word for word to a NOTE line on the same item, which only migrate writes; CLOSES and SUPERSEDES lines, the reference units, headings, and column-0 head lines stay as written, their tokens counted. It prints the census before and after, a residual scan apart from the rewrite's tokenizer, one line per unit, and `migrated: <n>`; `--dry-run` computes the same census with no lock and nothing written; a second run migrates 0. The data function `unit.promote` is now `unit.migrate`.
- `ctx unit resolve` retires into `ctx unit get <unit>/<kind>/<id>`: a call refuses rc 1 with `ctx unit resolve retired: use get <unit>/<kind>/<id>, the path everything after unit# in an address`, and `resolve` joins the engine's static list of retired record verbs, so no module may take the name. The docs nudge reads tasks through `ctx unit get`. An overlay, rhythm, or script calling resolve moves to get.
- `ctx unit refs-to <unit>|<full address> [--all] [--json]` reads every REF and REFS value: one row per referrer item (unit, kind, id, and the ref value), a full address target matching itself and every address below it (a report its sections, `file#<path>` its symbols), the active units by default and `--all` every unit; a retired short form or a compressed `~/` form refuses rc 1 naming its full address, and a target no unit references refuses rc 1 `ERROR: no unit references <target>`. The data function `session.refs_to` answers rows and leaves the record engine.
- `ctx unit load` and `ctx unit board` print the viewed unit's addresses compressed as `~/` under one legend line (the load's map block, the board's head); stored data, `task show`, `entry show`, and `get` stay full, and a `~/` token copied into a write refuses rc 1 naming its full address. The fold protocol's batch refs are `unit#<unit>/entry/<slug>`.
- `ctx unit search` moves onto the shared search syntax: `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]`, the query first; `--unit=<unit>` replaces the positional unit and reaches any unit, closed ones included, `--all` widens to every unit, and the default covers the active units; `--type` replaces `--entity`; `--mode` defaults to exact; `-l` retires. Each row carries module, container, type, id, address, snippet, read (`ctx unit get <path>`), and label `closed` for a closed unit, and `--json` answers `{query, mode, total, rows}`, total counting every merged row before the limit; `entity_type`, `entity_id`, `section`, `score`, `total_matches`, `results`, and `unit` are gone from the verb's answer. The retired forms refuse rc 1 naming the new one, for example `search: error: --entity is retired: use --type=<type> (ctx unit search "<query>" --type=<type>) (ERR_INVALID_ARGUMENT)`; a `--unit` no storage holds refuses rc 1 `ERR_ENTITY_NOT_FOUND`. The unit state is no longer searchable by any search: the unit data file declares it `unsearched`. The record function `search.query` keeps its own answer shape and accepts `--limit=0` for every result.
- `ctx docs query --search` retires for `ctx docs search` (Added): a call refuses rc 1 with `ctx docs query: --search is retired: use ctx docs search "<term>" [--repo=<repo>]`.
- Module names and namespaces: a module's namespace is its installed module name, and a data file names none: a `namespace:` line refuses as an unknown field naming the fix. Module names are lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit: the installer and `--as` refuse any other, discovery warns and skips it, the compose leaves it out, and the data reader refuses it as a namespace; the refusal wording gains `, starting with a letter or digit`. A name both module roots hold is served by the workspace module's data file, where it refused as a duplicate namespace before, and the installer's duplicate namespace check is now its module name collision. A module installed under an alias stores under its installed name, a root its data file declares applying only under its own name, so an aliased install of a module that declares a root stores in a folder named after the alias. The installer refuses an install whose storage root another installed module resolves to, or that two modules of the package share, naming the root and `--as=<module>=<name>`, and it refuses an unreadable package data file rc 1 and an unreadable workspace one rc 2. The storage core's data reader refuses an extension module rc 2 (its store calls refusing `ERR_STORAGE_READ`) when the install record area or one of its records exists but cannot be read. A part hook or a verb reaches its own module by its folder name.
- The module library's call signatures: the store functions (`store_list`, `store_get`, `store_get_into`, `store_put`, `store_delete`, `store_changes`, `store_batch`, `store_scan`, `store_search`, `store_promote`) and `lib_lock` take no namespace argument: the library finds its caller from the calling script's absolute path at the first storage call and serves that module's namespace alone, refusing a script run by a relative path or one outside any module folder with one line (`ERR_INVALID_ARGUMENT`); `store_modes` takes `--own` in place of a namespace, and `store_namespace` names the caller's. `data_get` and `data_emit` retire: a module reads another module's entity through that module's `ctx` verbs.
- The data file and `store-data`: a `modes:` line refuses as an unknown field naming the fix, since search modes are registered by the driver; `store-data <namespace>` answers eleven fixed lines where it answered twelve, the fallback root on line 12 under `--with-fallback` and the rules from line 13 (lines 13 and 14 before); its refusal of an unexpected argument reads `(store-data <namespace> [--with-fallback] [--with-fields] [--with-unsearched], or store-data --list)`, and a repeated flag refuses rc 1. A ranked mode over a namespace whose data file declares no search schema refuses rc 1 naming exact.
- The driver card and the store contract (contract 3), for a driver kept outside this repository: the card's `search_modes` is a list of `{name, description}` objects, and the resolver refuses a bare name list; the mode refusals read `is not registered; registered modes` from a driver and `answerable modes` from the unit and docs searches. `store.get` takes one or more keys: one key answers byte for byte as before, and two or more answer one compact JSON line `{namespace, items}`, an item per asked key in the asked order carrying `value` (a JSON string), `value_b64` for a value holding a NUL byte, or `missing`, one miss never refusing the batch; a driver that refuses the batched form still serves every shipped reader, which replays one key reads (slower, the same answers). The storage core ships the codec `store-pack` beside the resolver; a drawer without it answers the batched form rc 2 `ERR_STORAGE_READ` naming the missing codec. A unit write now makes one batched read of its artifacts and one batch.
- Reserved names: `search` is statically reserved and `get` is a unit verb, so no module may take either; `store` is a builtin, so an extension module named `store` warns and is skipped at discovery and a package module named `store` refuses as a builtin collision; `store#` addresses name the store module.
- Packages: `ctx package install` writes one `package.<name>: <source> [--as=<module>=<alias>]...` line into the workspace configuration and `ctx package uninstall` removes it, so a package installed before this release reads as installed but not declared (drift) in `ctx package list` until a re-install writes its line. A bare `ctx package install` installs every declared package the install record lacks, where it refused as a usage error; the install usage reads `ctx package install [<package>] [--as=<module>=<alias>]...`, and the unknown sub-verb text names three sub-verbs. The install record gains one `module <installed> <original>` line per module, read only by the installer. The missing installer and uninstaller refusals no longer name the private script path.
- Corpus writes serialize: the docs write verbs hold the storage library's docs lock across their whole read, edit, and put, so a concurrent writer waits up to 60 seconds, then refuses rc 2 `ERR_STORAGE_LOCKED` (see Fixed); the docs plugin refuses rc 2 `the storage core library has no lock (need: the storage core of this release) (ERR_DRIVER_NOT_FOUND)` beside an older storage core, and its JSON decoder now ships in the storage core (`the storage answer decoder is missing (need: the storage core)`). `ERR_SCHEMA_VIOLATION` is a tier 1 code the module library owns: its field validator and the docs module both answer it, the docs refusals keeping their text and rc 1.
- `ctx docs nudge`, the backlog file form, refuses rc 2 by its cause, where it printed one `ctx docs nudge: the storage core cannot list the module store roots, so the file is not read (need: the storage core) (ERR_DRIVER_NOT_FOUND)`: with no storage core or no data reader, `ctx docs nudge: no storage core lists the storage layer's roots, so the file is not read (need: the storage core) (ERR_DRIVER_NOT_FOUND)`; when the storage core refuses the root list (a module data file it cannot read refuses the whole list, never a partial one) or cannot name the module's own namespace (derived from its folder since this release; a failed or empty lookup never counts its own root as another module's), one `ERR_STORAGE_READ` line. Its rc 1 refusal of a path inside another module's root names `another module's storage root`.
- `ctx unit list` carries the leftovers nudge: the first listing of each local day runs the storage layer's leftovers probe once and, when the record's storage holds anything beyond its documents, prints after its answer, on rc 0 alone, one stderr line, `NUDGE: the record's storage holds <n> items (<bytes> bytes) beyond its documents`, naming the dry run `ctx unit migrate --sweep --dry-run --all` as the next step and the human's word before any sweep; stdout is unchanged. The day's mark is `.contexture/tmp/unit-leftovers.stamp`; a driver without the probe pays one refused call a day and prints nothing.
- The storage layer wording, text only with every exit and error code unchanged, so `store` means the store module wherever an agent reads it: the unit record functions' fallback failure lines read `the storage layer read failed`, `the storage layer list failed`, `the storage layer batch failed`, `the storage layer promotion failed`, `the storage layer search failed`, and `the storage layer search answer is malformed`; the posix and fts5 lock folder and lock holder lines, the `ERR_STORAGE_LOCKED` line (`the storage layer's namespace '<ns>' is locked (60 s timeout)`), and the search failed fallback; the six posix `storage.health` details and the locked detail of both drivers (`ctx unit diagnose` and its `--json`); the fts5 open refusals (`cannot read the storage layer's database`, `cannot create the storage layer's database`), its `ERR_STORAGE_SCHEMA` line (`the storage layer's database is at schema <v>` ... `move the database aside`), and its derive and read refusals; the resolver's `ERR_DRIVER_PROTOCOL` line for a card with no store family (`contract 3 serves the store family alone`); the posix `store.changes` refusal (`the storage layer keeps no change log under the posix driver; namespace '<ns>' reports its delta through its module (changes: <value>)`); the migrate root move line (`root move: nothing moves, the storage layer keeps no fallback`); `ctx docs gate --drift` under a store driver (`[DRIFT NOTICE] the storage layer's corpus carries no incoming changes; drift over a shared storage layer is deferred`); the docs laws `docs-are-code` and `corpus-untracked` and the docs module description in the composed law layer, the docs help lines, and the docs uninstall line (`the corpus data stays in the storage layer`); the help of `ctx unit load`, `migrate`, and `list` and `ctx rhythm current`; the core `@layout` storage line, the unit module's summary and description, the corpus, the guides, and the storage README.

### Added

- The `store` builtin module (`base/.contexture/modules/store/`, data root `.contexture/store`), verb first, `ctx store <verb> <container>[/<id>]`, the operand the path after `store#` in an address. A container is declared by `ctx store put containers/<name>` as one record of the builtin `containers` container: a one-line description (printed by `ctx store list containers`), a minting, given (the writer's id) or generated (the date and five lowercase letters or digits, printed at the put), and one field line per field, `<name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]` (a trailing blank, a doubled blank, a clause after one-of, a reserved name, or a default on a required field refusing), `ref` built in and taking full addresses. Records take `put` (create only), `set` (update only), `delete` (the id retired in the declaration for good), `get` (one record or one declaration whole, `--json`), `list` (one line per record, filtered by exact equality on declared fields with AND, a list field matching any item, an absent field its current default, uncapped; `list containers [--dropped]`), `check` (every record against the current declaration, one line per record and field, rc 1 when any breaks it), and `search` (`ctx store search "<query>" [--container=<c>]` in the shared syntax, a row's type its container's name). Values pass as `--<field>=`, `--add-<field>=`, `--remove-<field>=`, `--unset=<field>`, and `--stdin=<field>`; an id is unique whatever its case and never handed out again. Declarations change forward only (an optional field at once, a new required field or a tightened one-of set binding new writes, a removed field cleared by `--unset`, the minting changeable either way); `delete containers/<name>` drops a container, its records removed and its declaration kept dropped with every id retired, and a later declaration of the name starts fresh and inherits the retired ids. Every write refusal is rc 1 on one line naming the field, the id, or the container, nothing written (`ERR_INVALID_ARGUMENT`, `ERR_SCHEMA_VIOLATION`, `ERR_ENTITY_EXISTS`, `ERR_ENTITY_NOT_FOUND`), in the validator's fixed check order. Its group joins every `ctx search` answer. Its laws `store-data` and `store-no-promise` compose into `@laws`, and its catalog line joins the README, `ONBOARDING.md`, and `docs/adoption.md`.
- `ctx search "<query>" [--type=<type>] [--mode=<mode>] [--limit=N] [--json] [--module=<name>]`, an engine arm: it runs every module that carries a verb named search, in discovery order, with the shared flags only, and prints one group per module (its rows, failed with its reason, or not searched) under a closing line naming what was searched, what failed, and what was not searched; no ranking crosses modules and zero hits is an answer. `--limit` counts per module (default 20); `--module` takes an installed name or an alias (an origin name when no installed module holds it); an aliased module's group carries an alias key. Each child runs bounded by `search.timeout` in the workspace configuration (a positive whole number of seconds, default 10), and a child past it is stopped with every descendant one process snapshot finds; a hangup, interrupt, or termination of the engine stops the running child the same way and exits 129, 130, or 143. Each answer is checked before it is trusted, and a child's stderr on success prints after the results prefixed with its module name. `ctx search --modes [--json]` lists the registered modes with their descriptions. Exit codes: 0 every searched module answered, 1 a bad argument, 2 a module failed with the other groups printed. Stated limits: a query cannot begin with a dash, and a process forked after the snapshot, or reparented before it by a double fork, may escape the stop.
- The shared get verbs: `ctx unit get <unit>/<kind>/<id> [--json]` prints one record entity whole in its canonical layout (a task with its REFS, an entry, a finding, a lane recipe or report whole or one section, the whole lane journal or one entry), read only and lock free, `--json` answering a section as `{unit, lane, artifact, section, content}` and a lane journal entry as `{unit, lane, artifact, entry}`; `ctx docs get <repo>/<slug>/<key>` prints one corpus entity; a missing entity refuses rc 1 named not found, so a dangling ref reads gone. Every search row's read is `ctx <module> get <path>`.
- `ctx docs search "<term>" [--repo=<repo>] [--type=<type>] [--mode=exact] [--limit=N] [--json]`: one row per matching corpus entity (an id keyed entry, a conventions rule, another one-token keyed entry, or the doc's header entity), `--type` taking rule, responsibility, contract, pitfall, caveat, entry, or doc, its rows naming the module's installed name; zero hits is rc 0.
- The mode registry: a driver's card registers its search modes with descriptions (posix exact; fts5 exact plus its ranked modes), read by one pair aware reader in the resolver; the core guarantees exact alone, and under `ctx search` a module that cannot answer a mode falls back to exact and its group says so.
- The module library's foundations: the field validator over the declared vocabulary (`fields_decl_check`, `fields_put`, `fields_set`, `fields_get`, `fields_own`, and their helpers, the engine `store-fields.awk`), opt in, a module declaring no fields untouched, defaults filled at write and read at their current value; a reserved field name list; the namespace lock `lib_lock` and `lib_unlock`, one per namespace in its own path family; the UTF-8 check `lib_utf8_ok`, `lib_utf8_file_ok`, and `LIB_UTF8_AWK`, the unit verbs its callers with their messages unchanged; the full address shape check `lib_ref_ok`; `store_namespace`, `store_get_into` for batched reads into files, `store_leftovers` and `store_sweep` with their text forms.
- The data file's field lines: a module declares its container's fields as repeated `field: <name>: <spec>` lines in the library's grammar, checked by `store-data` at every read (a refusal naming the line) and answered as tagged lines only under `store-data --with-fields`, so the plain and fallback answers and the fts5 schema signature stay byte for byte; the library's `fields_own`, `fields_put`, `fields_set`, and `fields_get` check every write against them under the library lock.
- Package declarations and aliases: `package.<name>: <source> [--as=<module>=<alias>]...` lines in the workspace configuration, written by an install and removed by an uninstall; `ctx package install <package> --as=<module>=<alias>` (repeatable, one per module) installs that module under the alias, its folder, laws, hooks, namespace, and storage root taking it, recorded so a re-install keeps it; a bare install takes every declared package not yet installed; the read only `ctx package list` prints declared against installed packages with versions, modules, and aliases (`<alias> (alias of <module>)`) and a closing line counting the declared, the installed, and the drift, refusing rc 2 when an install record area or record exists but cannot be read; `ctx help` lists an aliased module with its origin. A configuration line is never a go: boot never installs from it, and the bare install is itself the act the human approves.
- `ctx unit migrate --forward=<old prefix>=<new prefix>`, once per run: forwards the addresses of entities that moved to a new owner, every pointer token starting with the old prefix becoming the new prefix plus the same rest, each distinct forwarded address checked once through its new owner's get before any rewrite and lock (one that does not answer keeps its bytes under a named census class), a REF value whose first token ends in a colon forwarded with the colon moved to NOTE; the verb prints a forward line before the census, the census gains the address forward classes, and the residual scan lists every token still holding the old prefix; `--dry-run` and `--forward` come in either order before the operands; each side must be a full address prefix ending in a slash or a hash, and a placeholder character, a `file#` new prefix outside the workspace, overlapping prefixes, or a second `--forward` refuse rc 1 before anything is read. The data function `unit.migrate` gains `--collect`.
- The leftovers probe: `ctx unit diagnose --leftovers` (its `--json` key `storage.leftovers`, present only with the flag) and `ctx store check --leftovers` name what the storage roots hold beyond their documents, by kind with counts and bytes and no path (stray files, folders outside the key shape, empty folders, symbolic links, special files, unreadable folders, lock or write remnants, keys the root shadows, keys outside the document rules, and names holding a newline, counted and never parsed), through the posix driver's own method `storage.leftovers`; a data file's `unsearched: <key-pattern>` line declares a document the search schema leaves out (the unit state), read through `store-data --with-unsearched`.
- The leftovers sweep: `ctx unit migrate --sweep [--dry-run] [--delete] (<unit>...|--all)` and `ctx store check --leftovers --sweep [--dry-run] [--delete]` move every leftover into a stamped backup under `.contexture/backups/sweep-<stamp>/<namespace>/<root|fallback>/`, its layout kept, or with `--delete` remove it with no backup, never touching a document a verb reads, through the posix driver's own method `storage.sweep` (the unit side through the data function `unit.sweep`); the dry run takes no lock and writes nothing. A folder it cannot read or enter is never moved or removed, nor any folder above it, and is named; a name holding a newline or a symbolic link at a document key path refuses the run rc 2; a key folder holding no document moves as one item; the sweep acts in bounded batches that release the namespace lock between them, each re-checked and guarded; a root that holds another namespace's root refuses rc 1. The unit sweep refuses rc 1 before any walk when the installed unit declaration does not declare the state unsearched, and rc 1 for a unit whose keys both roots hold; with `--all` a key segment holding no unit reads `outside the units, key segment <segment>:`; a refusal midway first prints the units swept and a `stopped:` line with the run total and the backup stamp; a hangup, interrupt, or termination stops the sweep and its children and exits 129, 130, or 143. A sweep run holds the nudge back while it sweeps (its mark carrying its pid) and lets the next listing measure again.
- The unit law `sweep-consent`, composed into `@laws` after the store's laws: the agent never runs a sweep that writes without the human's word in the session; the dry run, which writes nothing, is the one form it runs without that word; on the nudge it tells the human what was found, runs and shows the dry run, and asks whether to move the leftovers into a backup or delete them; the nudge, a plan, or a word from an earlier session is never that word.

### Changed

- Faster record reads: `session.active` reads every state in one batched driver call and takes an optional unit, so `ctx unit search --unit` reads only that unit's status; each unit's artifacts read in one batched call; the exact unit search runs no held probe and no registry call; the posix driver, the resolver, and the library cut their per call processes; the docs module reads its corpus in one batched call, a docs module beside an older storage core reading it one doc at a time. Every answer stays byte for byte, pinned by a byte identity test of `ctx unit search` written before the change.
- The core law source (`base/.contexture/laws/core.md`): the `@subagents` search delegation bullet reads bounded against unbounded (a default `ctx search` is the dispatcher's own read beside the docs map, an unbounded record sweep stays lane work); the brief step names full addresses; the `@layout` storage line reads the store contract. The unit laws: the `@record` references clause and the knowledge and backlog REFS clauses name full addresses, the `@query` search, resolution, and cross-unit lines read `ctx unit search` on the shared syntax, `ctx unit get`, and `ctx unit refs-to` over REF values, and `sweep-consent` joins `@laws`.
- The stamps: `base/AGENTS.md` and `base/.contexture/laws/core.md` read v0.79.0, and the base-only golden is regenerated by the base compose, its header moving with the new core cksum and sources hash; the golden now composes the store module's preamble and laws beside unit, lane, and rhythm, and the unit's `sweep-consent` law.
- docs-discipline 1.8.0 (module and manifest in lockstep): `ctx docs search` and `ctx docs get` with the entity engine `docs-entity.awk`, the query's `--search` form retired, the library lock around the write pipeline, the batched corpus read, the nudge reading tasks through `ctx unit get` and refusing by cause, the module naming itself by its installed folder (an aliased install's search rows, addresses, reads, and hooks follow it), its data file's namespace line dropped, the decoder read from the storage core, and the storage layer wording in its laws, description, help, and messages. The seeded corpus conventions name `ctx docs search`; a conventions doc seeded before keeps its wording until the corpus is edited through the docs write verbs.
- storage-fts5 1.3.0: the card's `search_modes` as name and description objects, the batched `store.get`, the ranked mode refusal for a namespace with no search schema, and the storage layer wording in its refusals and health details.
- `ctx unit migrate`'s usage and help name `--dry-run`, `--forward`, and `--sweep`, its exit codes scoped to each form; `ctx unit list`'s help names the nudge; `ctx unit diagnose`'s help names `--leftovers`; the default diagnose and check output is unchanged.
- The guides: the README, `docs/the-engine.md`, `docs/the-record.md`, `docs/modules.md`, `docs/plugins.md`, `docs/units-and-lanes.md`, `docs/adoption.md`, the unit, rhythm, storage, and package READMEs, and `tests/README.md` carry the store, the shared search and get, the full addresses and the record's migrations, the namespace and package model, the library's foundations, the batched get, the leftovers probe, sweep, nudge, and law, and the storage layer wording; the modules guide's wrapper example shows the store's list wrapper; the adoption guide names `.contexture/store/` and `.contexture/backups/` among the workspace-owned paths and the full address migration among the update steps.
- The tests: the drivers and unit-verbs timing bounds that tripped under the parallel full gate (the namespace lock TERM cases, the fault mark and batch rename waits, the library lock holder, the lane verbs' held stdin races, the search TERM case, and the storage fault waits) widen to 60 s ceilings or read real readiness signals, every assertion kept; new tests across the projects, the new store-module project among them, pin the additions above, each null checked by its lane against the code it corrects.
- The corpus (not shipped): the store doc lands and the engine, record, modules, plugins, docs module, operations, and system map docs carry this release's rules, all through the docs write verbs, the audit reading clean.
- The workspace's own ideas (not shipped): the idea dump moves from its tracked file into a store container, then into the workspace's own store backed ideas module (list, get, add, pick, drop, and search, and no delete verb, tracked through ignore file exceptions), its law moving from the workspace overlay into that module's laws file, and the record's idea pointers forwarded to the module's addresses.

### Fixed

- The docs write pipeline lost an update when two writers edited one doc, and let two creators of one slug both land, since it held no lock across its read, edit, and put; it now holds the library lock around the whole pipeline (see Breaking).
- `store.list` under a prefix ending in a slash listed the keys of a folder's case twin on a case-insensitive filesystem; it now lists none, as the exact key rule says.
- A module listing that left a module out answered rc 0 as if whole: `store-data --list` now exits 1 when it left a module out (each one still named on stderr), `store_roots` answers the whole list or refuses rc 2 `ERR_STORAGE_READ`, and the installer's root collision check reads both listings' exits.
- The posix delete, alone or in a batch, left the folders it emptied; it now removes each one up to the namespace root, never the root, under the lock it already holds, so a dropped store container leaves no empty folder.

Commits in the range: bc2041f, e183ca1, 52e1b50, 62a2741, bd5989d (the workspace's idea dumps); c38ad1b (the JSON flattener moved into the storage core); 682a91b (the search mode registry in the driver card, docs-discipline 1.8.0 and storage-fts5 1.3.0); aeaf8a2 (the shared get verbs of the unit and docs modules); dcb5a03 (`ctx docs search` and the query search form retired); be3b20d (`ctx unit search` on the shared search syntax); fece7e0 (the `ctx search` fan-out); 8116558 (a workspace idea dump); 620a0ff (the unit search byte identity pin); e31f61b (the batched `store.get`); 7b73d5d (the unit and docs readers batched); 8a92b20 (a workspace idea picked); b17b6a3 (the one unit search narrowed and the exact search's probes skipped); 63213d2 (the per call process cuts); cfa94ac (the UTF-8 check in the module library); bf0ba50 (the full address shape check in the module library); e16e452 (the namespace lock in the module library); 4e80003 (the field validator and `ERR_SCHEMA_VIOLATION` in the module library); 59eb497 (the docs write pipeline under the library lock); 74584a5 (a workspace idea dump); 664994a (a module's namespace derived from its caller); c58cd5a (install aliases with `--as`); f8ed131 (package declarations in the workspace configuration); e0782f8 (`ctx package list` and aliases in help and search); a4dd19c, 9de4064, c810545, c655131, 10e9952, d8315b8 (the timing bounds widened for the parallel gate); 06b82ac (the store builtin and its declarations); 37a8565 (store records, ids, retired ids, and the write refusals); f51e6ea (the store list filter and check); a6b88fa (store declaration changes, drop, and re-declare); 7e57ab1 (the store search and its `ctx search` group); dd231b3 (the store's no freshness law, guide sections, and corpus doc); 3a3bb28 (the storage layer wording sweep); d7a75fc (the workspace's ideas moved into a store container); c8b79f6 (the workspace's idea dump file deleted); 0c00c0a (`get` answering the whole lane journal); ddde449 (`ctx unit migrate` rewriting every pointer into its full address); 2ac3d2b (every ref write taking a full address checked through its owner's get); 8abab72 (`resolve` retired into `get`); 9bed5e3 (`refs-to` over REF and REFS values); ad2be9d (the compressed load and board views); 3061562 (the guide sweep to full addresses and the core brief clause); e053b8d (data file field lines read by `store-data` and the library); bb8fee3 (a module listing that left a module out refused); f503259 (the workspace's own store backed ideas module); c02fc5d (the workspace's ideas law moved into that module); a846e0d (`ctx unit migrate --forward`); 576fd05 (the workspace's ideas module mapped to its test project); a796813 (the leftovers probe); 66c8306 (the storage layer wording in the docs module and the unit messages); 3ab1414 (the nudge's record file guard refusing a failed own namespace); 948a234 (the nudge's backlog file refusal naming its cause); 6fc91ad (the posix delete removing the folders it empties); f66c93e (the leftovers sweep); 4883e00 (the leftovers nudge of `ctx unit list`); 6031cd2 (the `sweep-consent` law); 677e41d (the storage layer wording in the storage core and the drivers); c0e78dc (the storage layer wording in the unit and rhythm help); 98ae93b (the v0.79.0 stamps, the regenerated golden, and the docs sync); and the release commit.

## [0.78.0] - 2026-11-10

MINOR: the core `@subagents` duty bar. The every-dispatch bullets become six numbered steps with a gate each: the brief, the boot, the load receipt, the journal, the report, and the dispatcher's read. The seven cross-cutting rules stay prose: search delegation, background, drift, report and journal landing, command streams, lane operations, and the journal every dispatch. The cannot-write fallback rides the report step; the passed-never-the-gate and read-the-report-whole rules ride the dispatcher's read step; the unresolved-REF rule moves into the boot gate. The lane module's four clauses (branch/worktree, landing, boundary-warning, drift) stay prose and unchanged, since they are the module's framing, and compose after the core steps. The core and base stamps read v0.78.0 and the base-only golden is regenerated. No plugin payload, manifest, or catalog path changes, so no plugin version moves and no package install runs; the adoption is the plain base apply plus the compose.

### Changed

- The core `@subagents` section (`base/.contexture/laws/core.md`): the six procedural bullets become numbered steps with a gate each (brief, boot, load receipt, journal, report, read); the seven cross-cutting rules stay prose; the cannot-write fallback rides the report step, and the passed-never-the-gate and read-the-report-whole rules ride the dispatcher's read step; the unresolved-REF rule moves from the load receipt to the boot gate; the lane module's four clauses are unchanged.
- The base stamps: `base/AGENTS.md` and `base/.contexture/laws/core.md` read v0.78.0, and the base-only golden is regenerated (the header moving with the new core cksum and sources hash, the `@subagents` block reworked, every other line byte-equal).
- The payload: no plugin payload, manifest, or catalog path changes, so no package version moves and the live adoption is a plain base apply plus compose, with no package install.

Commits in the range: 5616761 (the `@subagents` sequence and its gates, the v0.78.0 stamps, and the regenerated golden); and the release commit.

## [0.77.0] - 2026-11-10

MINOR: the dont-fool move. `dont-fool-yourself` moves from the docs module's laws into the core `@laws` as its own law, after `cli-doorway` as the eleventh core law, its text unchanged and its slug carried once in the composed layer. The core's composed law set reads eleven; the docs module's law set falls from nine to eight and `docs-discipline` re-installs at 1.7.0, the module and manifest in lockstep. `base/AGENTS.md` and the core header read v0.77.0 and the base-only golden is regenerated. The guides read the eight docs laws and the eleventh core-law bullet, and the corpus's `modules-r12` and `plugins-r2` rules read eight through the docs write verbs. The adoption runs in one breath: apply the base, re-install `docs-discipline` 1.7.0, then compose, because an installed 1.6.0 module beside the new core carries the law twice and the compose refuses the duplicate slug; a base-only upgrade that does not re-install in the same breath stops at that refusal.

### Added

- The `dont-fool-yourself` law in the core (`base/.contexture/laws/core.md`), after `cli-doorway` as the eleventh core law, its text byte-identical to the former docs law: every failure here returns something indistinguishable from a correct result and only a mechanical check catches it; null-check the instrument; grep locates and reading answers; absence claims are the highest-evidence claim and license deletion; the parts must sum to the named whole; read the exit code of the command you care about; read the primary record over a derived view.

### Changed

- The docs module (1.7.0): the module and manifest read 1.7.0 and the laws file carries the eight remaining docs laws; the docs module keeps its use of the law, read from the core.
- The base stamps: `base/AGENTS.md` and `base/.contexture/laws/core.md` read v0.77.0, the base-only golden is regenerated (its header moving with the new core cksum and sources hash, its body gaining the one law line), and the loader stays under its 2,048 B cap.
- The test pins: `tests/laws/module-laws.test.ts` and `tests/governance/overlay.test.ts` drop the moved slug, so the overlay's moved-law pin names the eight docs laws; the compose's duplicate-slug refusal keeps the overlay restatement guard directly tested.
- The guides: `docs/modules.md` reads the eight docs laws and `docs/the-engine.md` gains the eleventh core-law bullet.
- The corpus (not shipped): the workspace modules and plugins docs read the eight docs laws, through the docs write verbs, and the audit reads clean.
- The payload: `docs-discipline` moves to 1.7.0 and no other plugin version changes; the adoption applies the base, re-installs `docs-discipline` 1.7.0, then composes, the re-install before any compose.

Commits in the range: fa04179 (the dont-fool move into the core, the docs module's eight laws and 1.7.0, the pins, the golden, and the guide counts); and the release commit.

## [0.76.0] - 2026-11-10

MINOR: the module catalog. `ONBOARDING.md`, `docs/adoption.md`, and the README carry a one-line-per-module catalog of the four builtins (`unit`, `run`, `lane`, `rhythm`) and the six packages (`docs-discipline`, `ast-doc-graph`, `toolchain-filters`, `starter-rhythms`, `storage-fts5`, `git`), each line naming what the module gives and when to install it. The builtins ship with the base and need no install; the packages install through `.contexture/ctx package install <name>` on the human's explicit go at the act. The catalog names the audience split (the human chooses the packages, the agent reads the installed surfaces through `ctx help --all`) and the carriers (the module files and the package manifests under `plugins/<name>/manifest` for the summaries and versions, the module preambles and package READMEs for the descriptions). `run` reads as the base filter pack, filter-only and silent in `ctx help`, distinct from the toolchain filter pack; `git` is named unconditionally as a choice with no default, and the docs-discipline change-aware checks need git the tool either way. The README gains the catalog section, its TOC line, and the Git management line in the Docs list. The base and core stamps read v0.76.0 and the base-only golden is regenerated. No plugin payload or manifest changes, so no plugin version moves and no re-install is needed.

### Added

- The module catalog in `base/.contexture/ONBOARDING.md`: an `@modules` section between `@assess` and `@propose`, an intro naming the builtins' no-install rule, the packages' install on the human's go at the act, the `ctx help --all` and manifest pointers, and the audience split, then ten single indented lines, one per builtin and package.
- The module catalog in `docs/adoption.md`: `## The module catalog` between the topology and migration sections, the same intro and a ten-row table (`module`, `what it gives`, `when to install`).
- The module catalog in the README: the `The module catalog` TOC line after Installation, the `## The module catalog` section after the manual-install pointer with the intro and ten bullets, and the `Git management` line in the Docs list after Storage FTS5.

### Changed

- The base stamps: `base/AGENTS.md` and `base/.contexture/laws/core.md` read v0.76.0, and the base-only golden is regenerated by the compose, its header line moving alone (core cksum 2295450088-14625, sources 781957948-31338) with the body byte-equal.
- The payload: no plugin payload, manifest, or catalog path changed, so no package version moves and the live adoption is a plain base apply plus compose, with no package install.

### Fixed

- The README's install-scope claim: the install lands the package's extension-root files and recomposes the law layer, and a first docs-discipline install also seeds the corpus conventions when none exists, where the text claimed all install writes stay inside the extension root.
- The manifest pointer in the three guides: the summaries and versions come from the module files and the package manifests, and the descriptions from the module preambles and package READMEs, where the text claimed the package manifests carry descriptions and restated versions.

Commits in the range: e84271d (the catalog in the three guides); 14c3a16 (the v0.76.0 stamps and the regenerated golden); b6113ad (the install-scope claim and the manifest pointer fixes); and the release commit.

## [0.75.0] - 2026-11-10

MINOR: the module framings sweep. The modules state their ownership plainly: the lane artifacts stay within the unit's record, apart from its journal, and the unit owns them as record values; the lane law points at `@subagents` for the artifact shapes. The prose duties become numbered sequences with their gates: the fold, the backlog lifecycle, and the refresh; the unit close gains the generic gate step, and the docs close clause attaches to it. The docs module's preamble owns the corpus discipline with the data in the configured store, its nine laws gain `git-dependency`, its boot clause takes its trigger and the one complete marker, and its `@layout` duplicate goes. The ast-doc-graph summary reads the concept and the module gains its description; the guides carry the run filter pack, the summary-only example, the nine docs laws, the close gate step, and the unit audit term. The base and core stamps read v0.75.0, docs-discipline becomes 1.6.0, ast-doc-graph becomes 1.3.0, and no other plugin changes version. The docs module's git dependency is now a docs law, and the lane's moved git mechanics live in the git package (v0.74.0), the lane keeping the dispatch decision and the landing ownership. No payload or catalog path is removed.

### Added

- The generic close gate step (`base/.contexture/modules/unit/laws`, the unit close's step 4): run every installed close gate, and a red gate stops the close, before step 5 marks the unit CLOSED; the docs module's `@close` clause attaches at that step and keeps a unit does not close red, and the unit names no docs. The guide (`docs/units-and-lanes.md`) carries the step.
- The docs module's `git-dependency` law (the ninth docs law): the module requires git, and the change-aware verbs, the check, the gate, and the drift read git's delta; the change log stamps each write with the workspace git HEAD; a workspace without git loses the change-aware checks while the audit, the query, and the writes stand.
- The ast-doc-graph description block: the module owns the code and documentation graph, indexing the workspace's TypeScript sources and docs corpus into one graph and answering symbol, call-graph, rule, and pitfall queries, so an agent navigates code and docs by relationship rather than by search.

### Changed

- The base preambles and laws: the lane preamble says each lane keeps its recipe, journal, and report as lane artifacts within the unit's record, apart from the unit's journal; the unit preamble owns the lane artifacts, one record value per artifact, and drops the store namespace; the `@record` pointer gains `@close 1-3`, and the lanes clause points at `ctx lane` and `@subagents` for the shapes. The loader and core headers read v0.75.0, and the base-only golden is regenerated.
- The duty bar in the unit laws: the fold is numbered (plan, lane, check gate, finish gate) with its invariant tail prose, the backlog lifecycle is numbered (declare, activate gate, work, complete gate) with the declaration trimmed and readiness and no placeholders kept, and the refresh is numbered 1 to 6 with the audit gate; the fold's two gates close in the sibling form at the step's end.
- The docs module (1.6.0): the preamble owns the corpus discipline (the typed-block grammar, the read and write verbs, the audit, and the close gate) with the corpus data in the configured store; the boot clause reads "before the first specific lookup" (the index read whole with the `index complete: N entries` marker, then the general-level docs), docs-first points at it for the exact marker, the `@layout` duplicate is dropped, and corpus-untracked defers the guides to the workspace's own docs-sync rule.
- The guides: `docs/modules.md` names the run builtin's filter pack at both lines, the summary-only example names the version-less ast-doc-graph with its package manifest's install version, and the docs law count reads nine; `docs/units-and-lanes.md` carries the close gate step and names the unit audit in the refresh and close duties.
- The workspace overlay: the ideas block leaves (`AGENTS.workspace.md`), the rules moving into the ideas module's own laws at adoption, since the overlay and the module slugs collide in the compose.
- The live drawer (not shipped): the ideas module gains its description and its law fragment once the overlay's block leaves, so the idea dump rules live in the module; the docs-discipline 1.6.0 and ast-doc-graph 1.3.0 installs ride the adoption.
- The corpus (not shipped): the modules and plugins docs carry the nine docs laws, and the modules doc carries the run filter pack in its description and the `modules-r1` rule; all through the docs write verbs, and the audit reads clean.
- The payload: no removed path in the range, so the adoption is a plain apply; docs-discipline re-installs at 1.6.0 and ast-doc-graph at 1.3.0, and no other package moves.

### Fixed

- The fold's gated steps read in the sibling form: each gate closes its step, where the doubled `3. check: gate:` and `4. finish: gate:` labels broke the one module's numbered duties apart; the golden follows.
- The refresh and close duties in `docs/units-and-lanes.md` name the unit audit, not the journal audit, matching the unit `@close` and the engine guide.

Commits in the range: 7a60090 (the base framings and the duty bar, the v0.75.0 stamps, the overlay's ideas block removal, and the golden); b9b57de (the docs payload and 1.6.0); 380d95f (the ast-doc-graph framing and 1.3.0); 30dd114 (the guides); 2be202a (the fold's gate alignment and the golden); 2281e68 (the unit audit term); and the release commit.

## [0.74.0] - 2026-11-10

MINOR: the drawer's git management becomes a package and the core names no git. The git package (1.0.0) is a module with a preamble and laws and no verbs: its laws create the `@git` section after `@update` and append the boot ground clause for a repository. The core drops its `@git` block and keeps the 14-block skeleton, and its boot step 7 becomes the generic reconcile-the-working-state step; the loader names 11 generic sections. The lane's `@git` clause moves from the lane module into the package. Both work rhythms qualify their LAND `@git` references with the package, and starter-rhythms becomes 1.1.1. The onboarding asks the git choice with no default and states the docs-discipline module's git dependency as a fact. The guides and the lane-isolation retirement summaries follow, the base and core stamps read v0.74.0, and the golden follows. No payload or catalog path is removed, the git package arrives at 1.0.0, and no other plugin but starter-rhythms changes version.

### Added

- The git package (`plugins/git`, manifest and module 1.0.0, `kind: feature`, `part: module modules/git`): a module summary, version, and description, a laws file, and no verbs. The laws create the `@git` section after `@update` when installed (the gitignore strategy decided per topology and team choice at onboarding; the branch and worktree on demand with its push, merge, and cleanup mechanics) and append the boot ground clause (the `git status -sb` ground check for a git workspace, the upstream delta, and git wins over the record). The package README carries what it gives, the install on the human's go at the act with no default, the uninstall, the no-suite reason, and the docs module's git dependency as a fact. The real-catalog case proves the module and laws land, the `@git` section after `@update` with both clauses, the boot ground clause, and the uninstall restoring the pre-install layer bytes; the governance projects check names its no-suite reason, the areas map routes `plugins/git/**` to packages, laws, and governance, the forbid surface carries its README, and the payload-table pins ask the no-default choice and the dependency fact.
- The onboarding git choice: `base/.contexture/ONBOARDING.md` and `docs/adoption.md` carry the git package as a choice with no default (the installation set, the plan's choice line, and the install step on the human's go), and both state the docs-discipline module's git dependency: its change-aware verbs, the check, the gate, and the drift read git's delta, the change log stamps the workspace git HEAD, and a workspace without git keeps the audit, the query, and the writes and loses the change-aware checks. The README's adoption walkthrough names the git package choice.

### Changed

- The core (`base/.contexture/laws/core.md`, 14 blocks): the `@git` block drops, the skeleton runs `@laws` through `@update`, and boot step 7 becomes the generic reconcile-the-working-state step: the workspace's changes and the record's account of them, the evidence wins over the record, and a mismatch journals as work, never as a note; the version line reads v0.74.0.
- The loader (`base/AGENTS.md`): its second instruction names the 11 generic sections (`@laws`, `@layout`, `@module`, `@boot`, `@interact`, `@rhythms`, `@subagents`, `@refresh`, `@close`, `@handoff`, `@update`), and the version line reads v0.74.0. The composer's expected blocks drop `git`, and the core-source, loader-sections, loader, compose-base, module-laws, synthetic fixture, and golden tests follow; the golden header reads v0.74.0.
- The lane module (`base/.contexture/modules/lane/laws`): its `@append @git` clause leaves for the git package, and the lane keeps its dispatch, landing, boundary-warning, and drift clauses. The module-laws test pins the lane's subagent clauses and no `@git`, and the compose-base test pins the base-only layer with no `@git` section.
- Both work rhythms: the starter work's LAND line and the docs-discipline reference's LAND line qualify the `@git` reference (the shape lives in `@git` when the git package is installed), and starter-rhythms becomes 1.1.1; the docs-discipline reference stays package meta, so its plugin does not bump.
- The guides: `docs/the-engine.md` drops `@git` from the core block table and the loader's list and names the git package as the custom-section worked example; `docs/modules.md` carries the 14-block skeleton, the 11-name loader list, the package's `@git` after `@update`, and the package shape; `docs/plugins.md` names the package shape and the two no-suite reasons and carries the package entry; `docs/units-and-lanes.md`'s boot step 7 reads the generic reconcile with the installed package's specifics; `docs/overlays.md` notes that the overlay's `@append @git` addresses the package's section; `tests/README.md` carries the 14-block, 11-name, real-catalog, and no-suite lines.
- The lane-isolation retirement summaries: `docs/plugins.md`, `docs/modules.md`, and the corpus's plugins and system-map entries place the moved git clauses in the git package beside the lane module's subagent clauses.
- The corpus (not shipped): the modules, plugins, and system-map docs carry the package, the 14 blocks, the 11-name loader, the package's `@git` after `@update`, the lane's subagent clauses, and the retirement summaries; all through the docs write verbs, and the audit reads clean.
- The payload: no removed path in the range; the removed-path listing reads empty over `base/` and `plugins/`, so Updating steps 6 and 8 have nothing to delete, and the adoption is a plain apply plus the git install on the human's go.

### Fixed

- The lane-isolation retirement summaries no longer place the moved git mechanics in the lane module: the five entries (`docs/plugins.md:77`, `docs/modules.md:111`, and the corpus plugins-o1, plugins-r9, and system-map plugins) name the git package for the git clauses and the lane module for the subagent clauses.

Commits in the range: 3f97ef4 (the core `@git` drop, the generic boot step 7, the 11-name loader, the composer, and the tests and golden); 8ac6f1b (the git package, its tests, and the onboarding pins); 979495d (the qualified LAND references and starter-rhythms 1.1.1); 30ec9ca (the guides and the onboarding); 630971a (the lane-isolation retirement summaries); and the release commit.

## [0.73.0] - 2026-11-10

MINOR: the unit's session load fires a load-end point and the docs module uses the unit's hook points to nudge the docs at the moment a task starts and when a load ends. The unit load script fires load-end once, on the last page, after the page body and the load-complete line, with the unit, form, and page context, and the shipped points become seven; the docs module ships two handler files, task-landing (only on `CTX_ACT=start`, passing the started task) and load-end (the unit's in-progress tasks), and its nudge takes repeatable `--task` with the in-progress tasks as the default; the nudge's task list is carried one path per line, so a workspace root holding a space never word-splits, and a space-bearing case proves it; docs-discipline becomes 1.5.0; the guides follow. No payload or catalog path is removed, and no plugin apart from docs-discipline changes version.

### Added

- The load-end hook point (the unit module): the load script fires it once, when the page is the last, after the page body and the load-complete line, with the unit, form, and page context, and a block hook fails the load rc 1; load-pre and load-post still fire on every page. The presence census expects the seven derived points (stamp, task-landing, close, load-pre, load-post, load-end, refresh), and `tests/hooks/around-verbs.test.ts` pins the once-at-last-page firing and the block stop.
- The docs module's two handler files (`plugins/docs-discipline/.contexture/extensions/modules/docs/hooks/task-landing` and `hooks/load-end`, mode 0755): task-landing runs the nudge only when `CTX_ACT=start`, passing the started task from `CTX_SLUGS`, and load-end runs the nudge on the unit's in-progress tasks at the load's end; both are non-block and small, and with the docs module absent the unit's points fire silently.
- The nudge's task parameter (`--task=<slug>`, repeatable, the unit form only): a named task nudges regardless of status, the backlog-file form refuses the parameter, and with no task the default reads every IN_PROGRESS task through `ctx unit task list`; `docs_task_files` and `docs_exec_tasks` replace `docs_active_task`, the engine forces a named task through `DOCS_NUDGE_TASK`, and the handler, nudge, force, and package tests pin the behaviors.
- The space-bearing workspace case (`plugins/docs-discipline/tests/integration/space-root.test.ts`): the nudge's default and `--task` forms and both handler files run rc 0 with empty stderr under a workspace root holding a space.

### Changed

- docs-discipline becomes 1.5.0: the module and the manifest, the README's hook and nudge prose, and the census allow-list follow; the two hook files are the module's use of the unit's points, not a new point of its own.
- The guides: `docs/modules.md` ships the seven points with load-end's firing and last-page context, names the two handler files, and its Hook files cross-reference reads seven; `docs/plugins.md` carries the handler files; `tests/README.md` names the hook coverage.
- The corpus (not shipped): the modules doc gains the seven points and the handler sentence, the engine doc names the unit's point dependency, the docs-module doc carries the nudge's named or in-progress tasks, the operations doc carries the responsibility, the plugins doc carries the handlers, and the docs-module dependency names the unit's points; all through the docs write verbs, and the audit reads clean.
- The payload: no removed path in the range; the removed-path listing reads empty over `base/` and `plugins/`, so Updating steps 6 and 8 have nothing to delete, and the adoption is a plain apply.

### Fixed

- The nudge's task-file list and the handlers no longer word-split under a workspace root holding a space: `docs_task_files` writes one task-file path per line and `docs_exec_tasks` reads the list line by line, and the nudge builds the named slugs safely; before, a root with a space split the awk file argument. The new space-bearing case proves the fix, and the two new nudge lines join the census allow-list.
- The guides count the shipped hook points as seven: `docs/modules.md`'s Hook files cross-reference now matches the same guide's Seven points ship and the corpus's seven names.

Commits in the range: 20d7eec (the load-end point, its fixtures, and the seven-point census); 3e3a439 (the docs handlers, the task nudge, and docs-discipline 1.5.0); f2fe097 (the guides); 0318ca3 (the space fix and its case); 51d69c6 (the seven-points guide line); and the release commit.

## [0.72.0] - 2026-11-10

MINOR: the composed law layer is framed for the agent that reads it. The loader names the layer's generic core sections and states that every module adds its own sections, clauses, and duties, each duty followed as steps in the framed order with its gates, and that the laws bind; the source-of-truth law becomes the positive record law; the corpus gains the module independence rule and the framing leak rule; a governance census derives the loader's named set from the core law source and reads red on a module-owned section, a custom name, or a missing module; the core block order puts the boot after the layout and the layout lists the read order; both work rhythms take the verdict-on-the-specification and framing-leak steps, and starter-rhythms becomes 1.1.0; the guides follow. No payload or catalog path is removed, and no plugin apart from starter-rhythms changes version.

### Added

- The loader section census, `tests/governance/loader-sections.test.ts` (rule id modules-r-cqgw9): it reads the core law source's 15-block skeleton, drops the four record-grammar sections, inserts the composer's `@module` after `@layout`, and compares the result in order against the generic sections the loader's second instruction names; a planted `@record`, a custom name, a missing `@module`, and an absent frame each read red, and the shipped loader reads green. `tests/support/areas.ts` routes `base/AGENTS.md` and `base/.contexture/laws/**` to laws and governance, so a loader or core-source change selects the census; `tests/support/rule-reasons.txt` carries the independence rule (modules-r-pd48k) with its reason.

### Changed

- The loader (`base/AGENTS.md`, line 2): read `AGENTS.generated.md` WHOLE as the composed law layer; its generic sections are `@laws`, `@layout`, `@module`, `@boot`, `@interact`, `@rhythms`, `@subagents`, `@refresh`, `@close`, `@handoff`, `@git`, and `@update`; every module adds its own sections, clauses, and duties, so expect more than that list, and follow each duty as steps in the framed order, gates included; the laws bind; never edit it. The loader is 1,079 bytes, under its 2,048-byte cap. A harness entry point that copies the loader rather than symlinking it keeps the old line and should be refreshed.
- The source-of-truth law (`base/.contexture/laws/core.md`): the positive record law replaces the negative one: the record is the work's durable memory, what a fresh context resumes from, the events that happened, the decisions made, and the state they left, across compaction, tool change, and break; because the work's continuity depends on it, it holds whatever else that continuity needs, the reasons, the open threads, and the evidence behind them; the workspace and the commands' results show what is, and the loaded layer and its sequences say what to do.
- The core block order: `@boot` moves from after `@query` to after `@layout`, and `@layout` lists the loader, the generated layer, then the workspace and local overlays, following the read order. The composed layer reads laws, layout, the module preambles, boot, the record grammar, interact, rhythms, subagents, refresh, close, handoff, git, update. The composer's expected blocks, the core-source skeleton pin, the golden, the synthetic fixture, and the engine guide's table follow; an overlay that replaces `@layout` or `@boot` should re-check its copy.
- The corpus (not shipped): the modules doc gains the independence rule (modules-r-pd48k), a module contributes to a core generic section or its own artifact and never into a workspace-owned rhythm or another module's framing, and the framing leak rule (modules-r-cqgw9), the loader names the generic sections only and the core restates no module's framing; it states the four record sections as the unit module's own framing and names the loader's generic list. Both rules land through the docs write verbs and the audit reads clean.
- Both work rhythms: step 3 reads the human's verdict on the specification, and step 7 gains the framing leak check (the loader names only the generic sections and the core restates no module's framing). The starter rhythm (`plugins/starter-rhythms`), its README, and the docs-discipline reference (`docs/work.md`) and its README follow; starter-rhythms becomes 1.1.0, and docs-discipline stays 1.4.1, since its reference docs are not its installed payload.
- The guides: the README names the loader's second instruction and the composed layer's sections; `docs/modules.md` carries the independence wording, the four record sections split from the three generic workflows, the loader's generic list, and the module-preamble placement; `docs/the-engine.md` carries the frame, the order table with the boot after the layout, the about-a-kilobyte measure, and the table-note sentence; `docs/the-record.md` restates the positive record law; the starter README glosses the record law and steps 3 and 7; `tests/README.md` names the census and the core-source routing.
- The payload: no removed path in the range; the removed-path listing reads empty over `base/` and `plugins/`, so Updating steps 6 and 8 have nothing to delete, and the adoption is a plain apply.

### Fixed

- The areas map routes a core-source change to the governance censuses: `base/.contexture/laws/**` selects laws and governance, so a core.md change runs the loader section census and the surface censuses, where it ran the laws project alone.
- Both work rhythms' step 7 lines name the generic sections, not core-owned ones, so the leak check speaks the shipped term and matches the corpus rule; the starter rhythm and the docs-discipline reference agree.
- The engine guide carries the table-note sentence the ground mapped: the loader names the generic core sections only, the four record sections are the unit module's framing, and each `@module` preamble belongs to its module.
- The test timeout bound: the vitest config's testTimeout rises to 240,000 ms, and the three fold-defects tests carry the same bound, where the fold protocol's and fold-defects' tests ran 100 to 120 seconds under host load and timed out the staged prerelease gate; the tests alone run faster. Tests only, no shipped path.

Commits in the range: c1c0854 (the loader frame, the record law, the census, and the golden); 59c481c (the layout read order and the boot after the layout); 9c00059 (the rhythm steps and starter-rhythms 1.1.0); f041c11 (the guides); d546c60 (the core-source areas route); 1d68692 (the generic leak-check wording); dc9ff41 (the engine guide's table sentence); fe215df (the fold-defects test timeouts); ebde3af (the suite timeout bound); and the release commit.

## [0.71.0] - 2026-11-09

MINOR: the builtin lane and rhythm modules move from the extension root to the workspace modules root, beside unit and run, so the extension root holds only installed packages. The help listing and the composed law layer list them with the workspace modules, the builtin set becomes one shared engine reader, the update path seeds its tag tree with `extensions/modules` when the drawer holds the package overlay root, and the law golden regenerates. No plugin payload changes, so no plugin version moves and no re-install is needed.

### Breaking

- The payload moves 12 files: `base/.contexture/extensions/modules/lane/{laws,module,scripts/create,scripts/record,scripts/report,scripts/show}` to `base/.contexture/modules/lane/` and `base/.contexture/extensions/modules/rhythm/{README.md,module,scripts/current,scripts/list,scripts/resolve,scripts/show}` to `base/.contexture/modules/rhythm/`, byte for byte except the rhythm README line that names its root. `base/.contexture/extensions` then carries no tracked payload file. Updating past this release deletes the 12 old live paths by its removed-path listing (Updating step 6) and the apply adds the new ones; the emptied `extensions/modules/lane` and `extensions/modules/rhythm` folders go while `.contexture/extensions` itself stays where installed packages live. A leftover lane or rhythm under the extension root now collides with a builtin, warns `skipping extension module <name>: collides with a builtin`, and is skipped.
- `ctx help` lists lane and rhythm with the workspace modules, before the installed extension modules, where they listed after them; the composed law layer's `@module` order follows. The per-verb output is unchanged.
- The payload declaration drops `extensions` and names `modules/lane` and `modules/rhythm`: `base/AGENTS.md` and `base/.contexture/{ctx,package-install,package-uninstall,storage,laws,modules/lane,modules/rhythm,modules/run,modules/unit,ONBOARDING.md}`.

### Added

- The engine's one builtin reader: `is_builtin` and its private verb `ctx _builtin` hold `unit`, `run`, `lane`, and `rhythm`, and the engine's discovery, reserved exemption, extension skip, filter and hook scans, the composer, and the package installer all read it, so the builtin sets can no longer split.

### Changed

- The unit verb library's rhythm resolve candidates and the four rhythm scripts' drawer depth move from the extension root to the workspace modules root, so `ctx rhythm list`, `show`, `current`, and the stamp check of `ctx unit record --rhythm` and `ctx lane create --rhythm` read the moved module.
- The update path's payload compare seeds the scratch tag-tree copy with `extensions/modules` when the live drawer holds `.contexture/extensions`, since `diff -rq` does not descend into a folder the tag side lacks: an installed package under the extension root reads as the workspace's own, its install record naming its files, while a module folder under `extensions/modules` a tag shipped under `base/` still prints and reads a missed delete by the tags.
- The corpus (not shipped): the modules, the-engine, system-map, and operations docs name the four builtins and the shared reader, place lane and rhythm in the workspace modules root, carry the moved payload declaration, and the operations apply step carries the compare seed and the extension-root reading.

### Fixed

- The law golden regenerates: the compose output changes in line 1's sources hash and in the `@module` order (lane, rhythm, and unit come first with the workspace modules), nothing else; `tests/laws/fixtures/base-only.golden` follows.

Commits in the range: 300a327 (the payload move); 0d6c18f (the shared builtin reader); 372954e (the guides, the payload declaration, and the update path); d55bed1 (the tests, the compare seed, and the v0.71.0 golden); 9473c51 (the docs review fixes); d9d583e (the composer skip pin); and the release commit.

## [0.70.2] - 2026-11-08

PATCH: the update path lists every removed payload path and shows every leftover. The removed path listings of Updating steps 6 and 8 and the dev loop run with rename detection off and remove the folders their deletes empty, ending a successful run rc 0; the payload compare shows a module folder or the templates folder left behind while dropping the workspace's own folders and files at the drawer's top; its reading tells a missed delete from the workspace's own by the tags; the adoption procedure and the guide name the `.contexture/tmp/` ignore line. The payload change is `.contexture/ONBOARDING.md` alone; no plugin payload changes, so docs-discipline and storage-fts5 are unchanged.

### Changed

- Updating, for a workspace updated by the earlier steps from a version before the session to unit move: it may still hold the session module folder, the lane module folder (and, from v0.58.1, the old storage module folder), and the templates folder; every ctx call then warns about skipping those modules and `ctx lane` refuses as an unknown command. Rerun the new listing from the version that was live before that update, or read the new compare and remove only the paths a tag shipped: the printed paths some tag shipped under `base/` (and a pre v0.60 plugin home under `.contexture/modules/`, replaced by the catalog install on the human's go), never the workspace's own lines (its modules, local drawer folders, installed packages, configuration, or an fts5 store's database).
- The `.contexture/tmp/` ignore line (the engine's scratch drawer) is now named everywhere a workspace sets its ignore lines: the adoption procedure (`.contexture/ONBOARDING.md`, payload), docs/adoption.md Topology and gitignore choices, and Updating step 9. A standalone repository adds it; a deny-by-default workspace adds it after its `!.contexture/**` whitelist line, which otherwise re-includes it. A drawer adopted earlier gains it at its next update (step 9); without it git status lists the scratch drawer untracked after ctx calls.
- The CHANGELOG 0.70.0 items that quote the earlier listing stay as history; a reader following them over a range with moves adds `--no-renames`.
- The corpus (not shipped): the operations apply step carries the listing, the folder removal ending rc 0, the compare's reading with the drawer top files, and the tags discriminator.
- Tests only, no adopter step: the governance payload-table project pins the three listings, the folder removing loop and its rc 0 end on planted paths, a census against any delete filtered git diff without `--no-renames` in the guides, the compare showing leftovers while dropping the workspace's top folders and files, the reading's tags discriminator and its two commands run over leftovers and workspace names, the tmp line in Updating step 9 and the deny-by-default block, and the two tmp lines of the adoption procedure.

### Fixed

- docs/adoption.md Updating step 6, Updating step 8, and the dev loop step list the removed payload and catalog paths with `git diff --name-only --no-renames --diff-filter=D`, piped into a loop that also removes each folder the deletes empty and ends a successful run rc 0. The earlier listing kept git's rename detection on, which reports a moved file as a rename and leaves it off the list: 22 of the 44 base paths v0.55.0 to v0.70.1 removes (25 of 48 from v0.58.1), and 85 of the 130 catalog paths (88 of 134 from v0.58.1); and nothing removed the emptied folders.
- The payload compare drops by whole line only the workspace owned names at the drawer's top: the four folders (`units`, `sessions`, `rhythms`, `tmp`) and the workspace's own files (the configuration `config`, the legacy `storage.conf`, an fts5 store's database with its wal and shm files, a macOS folder metadata file `.DS_Store`); a database relocated by `storage.database` is the workspace's own too. The earlier grep dropped every direct child of the drawer's top, its module folder, and the extension root's levels, which is exactly where a module or the templates folder left behind shows, so it read empty over a broken drawer. The compare now also prints the workspace's own modules, local drawer folders, and installed packages: empty is no longer the clean verdict, no missed delete is.
- The compare's reading tells a missed delete from the workspace's own by the tags, never the name: outside the install records and the legacy law layer, a printed path some tag shipped under `base/` (`git log --tags --format=%h -1 -- base/.contexture/<path>` names a commit) is a missed delete, and so is a folder under `.contexture/modules/` that a plugin shipped before v0.60 (the same command over `plugins/*/.contexture/modules/<name>/*`), that plugin's old home, which its catalog install replaces on the human's go; any other printed path is the workspace's own.

Commits in the range: 9c4ed98, 77c37ff, 2143a6c (the update path fix, its pins, and the adoption procedure's tmp line); 573fb57, 1840f2e, 73dfec8 (the review fixes: the drawer top workspace files, the loops ending rc 0, the tags reading); and the release commit.

## [0.70.1] - 2026-11-08

PATCH: a fully migrated workspace keeps no empty deprecated record root, and a refused store read never reads as an answer. The posix store removes `.contexture/sessions` once a move empties it, and `ctx unit migrate --all` removes it when it is already empty; a record function whose store prints neither its own refusal nor the resolver's line prints its call's fixed line with its code; `ctx unit diagnose` prints `active units: unknown` when its listing refuses, never 0. storage-fts5 1.2.2; docs-discipline unchanged.

### Changed

- storage-fts5 1.2.1 to 1.2.2 (see Fixed), the release's one plugin bump; the empty root fix touches no plugin payload, and docs-discipline is unchanged. An fts5 drawer re-installs storage-fts5 for the new health detail, on the human's go at the act.
- Updating: a workspace already fully migrated runs `.contexture/ctx unit migrate --all` once after the update to remove its empty `.contexture/sessions`; it prints `migrated: 0`. On macOS a folder metadata file (`.DS_Store`) left in the deprecated root keeps the folder, since the removal refuses while any entry remains; if the folder stays after the sweep, remove that file and the folder by hand.
- A custom file driver reading a fallback root keeps its own lifecycle: the removal is the posix driver's, and fts5 keeps no root and is untouched.
- Output that parsers meet: a consumer of `ctx unit diagnose --json` accepts null for `active_units`; a reader matching the old fts5 health detail text moves to the new one; a reader of a record function's refusal over a store that breaks the one line shape meets the fixed line with its code.
- No store call or process is added to a write: `ctx unit record` still makes store.get, store.get, store.batch, and a write that moves nothing runs no added removal; no store operation, answer shape, or code changes. The posix fallback removal returns at once for a namespace that declares no fallback, so no caller can aim it at the workspace folder.
- The guides name the removal throughout (the-record, the-engine's store contract, its `store.promote` row, and its drawer tree, the unit and storage READMEs, adoption, units-and-lanes, modules, and README), with the no unit limit beside every sweep claim; docs/the-engine.md and the unit module README name the three fixed fallback lines and state the resolver's line as the only store line that rides whole; the-engine's diagnose section names the unknown count. `ctx unit refresh` over a refused read still prints the board's line and then the audit's, as designed.
- Tests only, no adopter step: storage-faults rows through a wrapper resolver pin the silent, foreign, and foreign then real store lines on get, list, and batch, each to its one line; a diagnose case pins the unknown count; a store-fallback guard case pins that a put, a delete, or a batch that moves nothing leaves an empty fallback root in place; the migrate help test pins the no unit limit; the fts5-schema health case pins the new detail and that a store read lays the schema.

### Fixed

- The posix store removes the deprecated record root `.contexture/sessions` once it is empty: the move on first write (a put, a delete, or a batch) and the sweep's promotion remove the fallback root folder in the same call when their move empties it, by one directory removal that refuses silently while any folder or file remains, so a root still holding a unit or any other entry stays, nothing printed either way. Every fully migrated workspace kept an empty `.contexture/sessions` before.
- `ctx unit migrate --all`, or a named `ctx unit migrate <unit>`, over a store whose deprecated root exists and is empty removes it and still prints `migrated: 0` (the optional `store.promote` removes an empty fallback root when it answers none). Known limit: a store holding no unit at all reaches no promotion and keeps its empty root, the sweep then promoting nothing; the migrate help, the corpus rules, the unit and storage READMEs, and the guides state it.
- `ctx unit diagnose` never reports an ACTIVE count it could not read: when its listing refuses, the line reads `active units: unknown (<the refusal's message and code>)` (or `unknown (the record's listing did not answer)` when the listing printed nothing), where it printed `active units: 0`; every other line still prints, the exit code stays 0, and `--json` carries `active_units` as null. The help names the line and the exit codes: 0 the diagnosis printed, a part it could not read named in its own line; 1 an unrecognized option; 2 the storage resolver missing or no scratch folder.
- A record function whose store call refused with a stderr line that is neither the store function's own refusal nor the resolver's line prints the fixed line of its call with its code (`the store read failed (ERR_STORAGE_READ)`, `the store list failed (ERR_STORAGE_READ)`, or `the store batch failed (ERR_STORAGE_WRITE)`, for example `session.board: error: the store read failed (ERR_STORAGE_READ)`), where it printed that line whole with no code and whatever folder it named. Only a store that breaks the one line shape itself meets it (a crashing or third party driver, a shell error line); the shipped drivers' refusals and the resolver's lines read as before.
- storage-fts5 1.2.2: the `storage.health` degraded detail for a database file holding no table reads `database present, its schema not laid yet (the first store read or write lays it)`, where it said the first write lays it, though a read lays it too; the driver folder README and the package README state when the schema is laid (an absent file by its first write, a read of an absent file making nothing; an existing empty file at its first open, read or write).

Commits in the range: 0a5674a (the empty root removal); 82a0efa, e33dfa7, dcefac7, 7fee015, 365ce16 (the empty root review fixes); 55c9b20, b787b25, 948514e (the store refusal review fixes and storage-fts5 1.2.2); faa3427 (the diagnose unknown count); and the release commit.

## [0.70.0] - 2026-11-07

MINOR: the agent facing surfaces go through ctx. `ctx lane create` takes the brief as parameters and composes the recipe itself; a base `rhythm` module lists the rhythms, shows one, and names the rhythm in force, replacing `ctx unit index`; the engine builtins `ctx compose` and `ctx package install|uninstall` front the private composer and package installers, and the loader's first instruction runs `ctx compose`; `ctx unit list` replaces `ctx unit active` and `ctx unit units`; a lane artifact is referenced as `lane#<lane>/<recipe|journal|report>[#<claim>]` and resolves through ctx; and the shipped laws, rhythms, help, and verb output name ctx verbs, never record storage, held so by two new censuses. The boot proposes the rhythm with the unit. docs-discipline 1.4.1, storage-fts5 1.2.1.

### Breaking

- `ctx lane create` no longer reads stdin: the stdin recipe is retired for the brief parameters (see Added). A script that pipes a recipe refuses rc 1 with one line naming the five required flags and `ctx lane help create`, and nothing is written. Lanes created before keep their stored recipes and resolve, show, record, and report as before; only new lanes take the composed shape.
- `ctx unit index` is retired for `ctx rhythm list`: it refuses rc 1 as an unknown verb with the module help, and no retired name stays reserved, so `index` leaves the reserved module names and a workspace or package module may now take it. An overlay, hook, or script calling it moves to `ctx rhythm list`.
- `ctx unit active` and `ctx unit units` are retired for `ctx unit list` (see Added): each refuses rc 1 as an unknown verb with the module help and prints no replacement hint, and the `units --json` form is dropped. `list` joins the reserved module names while `active` and `units` leave them, since the reserved set reads the unit verb set; the retired `query` and `next` hints now name `list`. Overlays, rhythms, scripts, and notes naming the retired verbs move by hand to `ctx unit list` and `ctx unit list --all --repo=<repo>`. The unit verb count is 20.
- `ctx unit list --all --repo=<repo>` prints a different text than `ctx unit units <repo>` did: no `units <repo>: N units` header and no blank lines, one line per unit `<slug> [<STATUS>] <anchor>` with the anchor value alone, and the status as stored (units printed `[CLOSED]` for every status but ACTIVE). On a store not created yet every `list` form prints `no units yet` rc 0, where `units` refused rc 1.
- The payload apply hand deletes `base/.contexture/modules/unit/scripts/index`, `scripts/active`, and `scripts/units` from the live drawer (`git diff --name-status --diff-filter=D v0.69.0 v0.70.0 -- base/` lists them). The delete is load bearing: a left `units` script fails with an unknown view error, and a left `active` script keeps answering and keeps `active` reserved; the payload compare lists each one left.
- The reserved module names gain `compose` and `package`: a workspace or extension module of either name now warns `reserved name refused (shadow)` and is skipped at every dispatch, the composer leaves its laws out, and the package installer refuses it. The package installer also refuses a package module named `rhythm` as a builtin, as it refuses `lane`.
- The plugin install and uninstall scripts are retired, replaced by `ctx package install|uninstall`: those of ast-doc-graph, docs-discipline, starter-rhythms, storage-fts5, and toolchain-filters, and the worked example's. Run `.contexture/ctx package install <name>` and `.contexture/ctx package uninstall <name>`; a third party package still carrying its own wrapper installs through `ctx package` by its root path; the private `.contexture/package-install` and `.contexture/package-uninstall` stay as the implementations. A fresh adoption or a refreshed catalog folder loses the scripts, but a package whose version did not move keeps its old catalog folder, where the retired script still runs the private installer and the README still teaches it. Updating past this release, remove the retired `plugins/*/install` and `plugins/*/uninstall` from your catalog (`git diff --name-status --diff-filter=D <live-tag> <tag> -- plugins/` lists them), or refresh `plugins/` whole from the tag (docs/adoption.md, Updating step 8).
- Installing from one catalog into another workspace: the retired wrapper honored an inherited `CTX_ROOT`; `ctx package` ignores it and installs into the workspace whose engine runs the verb, so run that workspace's engine with the package root path (`<workspace>/.contexture/ctx package install <path>`).
- The installers recompose through `ctx compose`, and the absent composer skip is dropped: an install or uninstall into a payload without the composer now fails rc 2 after the overlay and its record land, the message naming `.contexture/ctx compose`.
- The stamp check (`ctx unit record --rhythm`, `ctx lane create --rhythm`) reads steps by the rhythm grammar: a step line opens with a number, a dot, and a blank, and every such line is a step in file order. Three kinds of workspace rhythm that stamped on v0.69.0 now refuse: steps written `N.GATE:` with no blank, prose holding a numbered line before a step, and files with CRLF line endings. They refuse as step not in, as reads `<the prose line>`, or with the name refusal, and `ctx rhythm list` names each defect. The dialect is LF; no CRLF handling is added.
- A stamp of a rhythm whose `@rhythm` line differs from its file name now refuses rc 1. The missing rhythm and missing step refusals name no folder: `ERROR: no such rhythm: <name> (ctx rhythm list names them)` and `ERROR: RHYTHM step <N> not in <name>`.
- A workspace or installed rhythm file whose name is not a rhythm name (a dot, a blank) no longer lists, where `ctx unit index` listed it; `ctx rhythm list` warns for such a file when it holds an `@rhythm` line.
- `ctx unit resolve` of an absent lane recipe or report now refuses rc 1 (`resolve: error: reference '<ref>' not found in unit '<unit>' (ERR_ENTITY_NOT_FOUND)`) in both views, where it printed one empty line rc 0; `ctx lane show` keeps its empty line. The canonical `unit#<unit>/lane/<lane>/<recipe|report>` of an absent document refuses on resolve too, while a write carrying it still lands (the write proves the lane only).
- A legacy `lanes/<lane>/<extra>/report#<claim>` or `report.md#<claim>` reference, with path segments before the artifact name, now refuses rc 1 as unsupported where it answered the lane's report claim; a legacy `lanes/` claim holding more than one hash takes the claim after the first hash, as the `lane#` shape does, where it took the text after the last.
- `ctx lane create` refusals and help: `--help` and `-h` print the full table `ctx lane help create` prints (they printed a two line usage), as do `ctx lane create <unit> --help`, `-h`, and `help` (a create with only a unit and the word help printed the missing flags refusal); a malformed unit refuses `lane create: error: malformed unit '<unit>' (ERR_INVALID_ARGUMENT)` rc 1 where the usage line printed; fewer than two arguments print the new usage line; an empty `--ref`, `--task`, or `--decision` refuses rc 1 as malformed (`malformed ref ''`, `malformed task ''`, `malformed decision ''`), as every other REF write does; an empty required or single flag counts as missing.
- Output that parsers meet: `ctx lane create`'s stdout grows from its one line `lane created: <lane> in <unit>` to that line, an empty line, the label `dispatch prompt (the subagent's launch message; never stored):`, and three prompt lines (`head -n 1` still reads the lane line); the board's stdout, and refresh's, gains a closing rhythm line and `session.board`'s JSON a `rhythm` key; a stamped `ctx unit record` prints a second stdout line; `ctx unit entry list --json` carries a `rhythm` key per entry after `group`; `ctx unit fold`'s plan, progress, and lane boundary lines change (see Changed); the lane verbs' library refusals read `lane record: error:`, `lane show: error:`, and `lane report: error:` (lane report's NUL and UTF-8 lines and lane show's missing data script line among them), where they read `<verb>: error:`; a record verb's refusal over a store failure is one line carrying the store's code (see Fixed). A script matching the old text needs the new.

### Added

- The parameterized `ctx lane create <unit> <lane-slug>`: required `--goal`, `--branch`, `--writes`, `--scope` (repeatable, numbered by the verb), and `--report` (repeatable); optional `--ref`, `--task` (`backlog#<slug>`), `--decision` (`journal#<slug>`), `--rhythm` (checked by record's rule), `--fact`, and `--substrate`; each as `--name=value` or `--name value`. The verb composes the recipe with its fixed BOUNDARY (the workspace boundary sentence, the runner rule, never a background process left running, the record door and the write scope), BOOT (every REF read, each TASKS and DECISIONS item read whole through `ctx unit task show` and `ctx unit entry show`, the load receipt riding as `--ref` lines), JOURNAL, and REPORT blocks, and prints the dispatch prompt, never stored. Each refusal is one stderr line before the storage call; `ctx lane help create`, `ctx lane create --help`, and `-h` print one table.
- The base rhythm module, an extension root module beside lane (every generated law layer gains `@module rhythm`): `ctx rhythm list` (origin labels, never paths; a workspace copy shadowing an installed one; the select line; grammar warnings on stderr, one per defect, a malformed gate whose number also breaks the order warning once, as the gate defect), `ctx rhythm show <name>`, and `ctx rhythm current <unit>` (the rhythm in force, the last stamped entry of the whole journal, and its next gate). One private resolve is the rule for record, lane create, list, show, current, the board, and the census, and record and lane create share one rhythm check in the unit verb library, record's refusal lines unchanged.
- A stamped `ctx unit record` prints the next gate line after `recorded entry`, and the board (and `ctx unit refresh`) ends with the rhythm in force line, read from `session.board`'s new `rhythm` field in the board's own data call.
- The engine builtin `ctx compose [--check]`: answered before discovery, it execs the core's private composer with its arguments, output, and exit code unchanged; a payload without the composer refuses rc 2 naming it; a sole `--help` or `-h` prints its usage; `ctx help` lists it.
- The engine builtin group, the install verb `ctx package install <package>` and `ctx package uninstall <package>`: a catalog name resolves to `plugins/<name>` at the workspace root, a value holding a slash is a package root path read from the working folder, and uninstall takes an absent catalog folder's name as the installed package's name; the package always lands in the workspace whose engine runs the verb. An install or uninstall runs only on the human's explicit go at the act, which the verb never checks; its help, `ctx help`, and core.md `@layout` state it. The group answers before discovery, so a broken module never blocks its usage, refusals, or help, while a package's part hooks still run module verbs, so a broken module's discovery warning can appear in an install's output. The private installers' lines pass through unchanged, labels included (`package-install: installed ...`, `package-uninstall: removed ...`).
- `ctx unit list [--active|--all] [--repo=<repo>]`: every ACTIVE unit with its next move (the retired active view, byte equal on one store), or every unit with its status as stored, filtered by repo.
- The `lane#` reference shape `lane#<lane>/<recipe|journal|report>[#<claim>]`, resolved by `ctx unit resolve` beside the legacy `lanes/` form and the canonical `unit#` form, each whole artifact printing what `ctx lane show` prints; the legacy whole artifact form `lanes/<lane>/<recipe|journal|report>`, which refused as unsupported, now resolves. The laws teach `lane#`; the writers keep accepting `lanes/`.
- The `<KEY> ::` claim form: a report or recipe claim resolves by the last head naming it, `@<claim>` or a column-0 `<KEY> ::` head, bare or inline (`<NAME> :: <text>`), its span reaching the line before the next non-blank column-0 line, blank lines kept; a document whose later head names a claim an earlier head also names answers the later span. A lane journal claim, `lane#<lane>/journal#<slug>` or the legacy `lanes/<lane>/journal#<slug>`, prints the last lane journal entry carrying that slug as `ctx lane show` prints it. A missing claim or slug refuses rc 1 as not found in the text and `--json` views, and a claim's `--json` prints the `lane.get` answer of its artifact.
- The censuses: the rhythm grammar census (`tests/governance/rhythm-grammar.test.ts`) over every shipped rhythm and the docs work copy, null checked by planted defects; the agent surface census (`tests/governance/surface-leaks.test.ts`) refusing the record storage pattern (the namespace lock family, the sessions folder, drawer, or directory wording, a bare module root) in the shipped laws, the rhythms, every verb's own `--help` and each sub-verb's, the run and unit `--diagnose` forms, and the engine builtins read from `ctx help`'s usage block, and refusing a help form that answers rc not 0 or with a stderr; the verb output census (`tests/unit-verbs/verb-output.test.ts`) running every unit, lane, and rhythm verb and sub-verb, keyed from the argv it runs through the parsed help tables above a floor of 43 keys, with a refusal family of missing entities, held locks, a read only unit folder, and a unit in both roots, under its own 300 s hook bound; the forbid grep refusing the composer path, the private installer paths, and `plugins/<name>/install` or `uninstall` on every main surface and the `ctx help` outputs; governance pins on the docs/plugins.md tree and the Updating step 8 cleanup; a composer change selects the engine project in `bun run test:changed`. Tests only, no adopter step.

### Changed

- The loader's first instruction runs `.contexture/ctx compose` and stops on a missing engine or a compose exit other than 0, reporting the compose's error line. A harness entry point that copies the loader, rather than symlinking it, should be refreshed; the old `sh .contexture/laws/compose` still works while the composer stays at its path.
- The boot and the restate name the rhythm: `@boot` 3 reads `ctx rhythm list` beside `ctx unit list`; `@boot` 4's proposal names the rhythm with the unit; `@boot` 6 reads `ctx rhythm current`; `@boot` 9 continues at the next gate `ctx rhythm current` names when the confirmed rhythm is the one in force, else at its first step (`ctx rhythm show <name>`); the `@interact` restate names the rhythm and its next gate; a new `@rhythms` verbs clause says the first entry after a confirmed rhythm carries its first stamp; `@rhythms` default 3 and the record laws name `ctx unit list`. Every boot runs `ctx rhythm list`, so each grammar defect of an adopter's own rhythms prints one stderr warning per boot, and an installed docs-discipline below 1.4.1 prints the docs-authoring step 10 warning until `ctx package install docs-discipline` runs on the human's go.
- `@subagents`: the brief bullet names `ctx lane create`'s parameters; the search delegation clause (the dispatcher never runs raw exploration, a lookup with unbounded output whose target it does not already hold, such as grep, find, a read to locate, a record sweep through `ctx unit search`, a census, or an earlier recipe read to learn a brief; the docs map, the index, an owning doc, and a ranked `ctx docs query`, is its own read; where the harness cannot dispatch, the agent explores in place); the re-verify bullet (re-run the report's commands; a doubted absence claim goes to a fresh lane); the load receipt rides as `--ref` lines; lanes are created from their brief parameters. The unit laws' lanes line follows, and the lane laws' boundary-warning clause says `ctx lane create` writes the boundary into the recipe and the dispatch prompt and forbids leaving a background process running.
- The cli-doorway clause: `@laws#cli-doorway` says the record's storage is the driver's, never listed, read, or written by path, a need ctx does not serve being a gap to report, and names `ctx rhythm current` beside `ctx unit` and `ctx lane` among the verbs the record is reached through. The reference clauses teach `lane#` and the `<KEY> ::` claim. The core `@layout` storage line names no unit module folder and lists the built-in posix driver among the storage core's parts; the unit module description drops implementation paths; core.md `@layout` names the generated layer composed by `ctx compose`, the law sources line without the composer, and the runtime line naming `ctx compose` and `ctx package install|uninstall` with the go clause. The record laws' composed `@close` 3 sends an audit finding no verb can repair to the human. The unit laws' named looks name `ctx unit list --repo=<repo>`. The golden and the sources checksum move.
- Help: the audit help sends a finding no verb can repair (a bracketed field line, an inline marker, a dateless slug, a missing THREAD, a slugless or dangling closer) to the human, never to a hand edit of the record or an entry minted only to quiet it; the resolve help states the claim spans and that the last head naming a claim, in either form, wins; the nudge help names its `<backlog-file>` placeholder, states the form rule (a first argument holding a `/` or ending in `.md`; any other value names a unit), and names the refused store roots by the module declarations the storage library lists them from; the check help gives the pushed range form for both corpus halves; `ctx unit help fold` names the `ctx lane create` command the plan prints above the manual; the NUL and UTF-8 byte refusals name a lane report as the one document they check and the `ctx lane create` flags as fields.
- `ctx unit fold` prints the one line `ctx lane create` command for the next lane: the plan's NEXT line reads `NEXT: create the first lane with this command (if absent), then fetch:` above it, where `(recipe: the manual below)` stood; the progress reads `NEXT: fetch lane <lane>:` when the lane exists and `NEXT: create lane <lane> with this command, then fetch it:` when absent, where `NEXT: fetch lane <lane> (create it with its manual if absent):` stood; the lane boundary reads `The orchestrator creates <lane> with this command and dispatches it:`. The manual stays as the lane's loop and reaches the lane through the composed recipe, boundary sentence included; the fold lane command's `--writes` value, and so every new fold lane recipe's write scope, grants the lane its consolidated and superseding entries over the general rule that a subagent never writes the unit's record.
- The composed REPORT block: its verdict line reads `VERDICT :: done, partial, or drifted, with one line why` (it read `VERDICT: ...`), and its claim line says each section opens at column 0 as `<NAME> ::`, its text on that line or its body indented two spaces below; the create help example and fold's lane command model `<NAME> ::` values. A recipe stored before keeps its text, and a report written with a `VERDICT:` colon line still does not resolve as `lane#<lane>/report#VERDICT`.
- docs-discipline 1.4.0 to 1.4.1, the cycle's one bump: the docs-authoring step 10 gate is renamed `TRACE+ACCUMULATE` (it could not be stamped as `TRACE & ACCUMULATE`); the docs-authoring and docs-drift steps name `ctx lane show`, `ctx unit task add`, and `ctx docs help check`; the docs laws drop the files driver folder sentence and their `@layout` line points at `ctx docs help` instead of the docs module README path; the conventions seed points at `ctx docs help check`; the nudge and check help above. A re-install takes the human's go at the act, and it never overwrites an existing conventions doc, so an adopter's corpus keeps the old `docs/drift` good field until it is updated with `ctx docs rule workspace conventions docs/drift --good="..."`; the old pointer still resolves.
- storage-fts5 1.2.0 to 1.2.1 (see Fixed); adopters on fts5 re-install it for the fix, on the human's go at the act.
- The payload apply (the operations RUN step and docs/adoption.md) runs `.contexture/ctx compose` after the copy and the hand deletes, and the live adoption's docs-discipline re-install is `.contexture/ctx package install docs-discipline`; the adoption chmod lists drop the composer, the private installers, and the plugin wrappers, since the builtins run them through sh; Updating step 8 deletes the catalog paths a release removed, or refreshes `plugins/` whole, since catalog meta moves no version.
- The guides name `ctx rhythm`, `ctx unit list`, `ctx compose`, and `ctx package`; teach the `lane#` reference shape and its claims; send the six audit classes no verb repairs to the human and name the two verb repairs; name the unit module as the actor that creates a bootstrapped unit; and mirror the cli-doorway verbs. The engine guide narrows its discovery warning claim to the builtins themselves, and the plugin tree drops the retired package root scripts.
- The corpus reverses two clauses that were lane corrections, never human rulings: modules-r19's never an engine verb and the-engine-r22's never engine verbs.
- A repository contributor rule, not payload: this repository's overlay gains the inner-workings law (a feature's inner workings are known only inside its implementation), claiming only the reach its censuses hold.

### Fixed

- A refusing run over a unit served from the deprecated root prints its refusal alone (a load page out of range, a claim the report lacks, and refs-to with no referrer printed the warning first), and a rc 0 run prints the warning once after its answer, the relay held in the verb library; a red audit (rc 1 with findings) no longer prints the warning. `ctx unit refresh` prints it once, after its answer, only on a rc 0 end (it printed two, one even on a rc 1 end); `ctx unit fold`'s views (the progress view, a lane fetch, a check or finish ending rc 0, the plan) print it after their answer (the progress view printed none); `ctx rhythm current` prints its line, then the warning, only on a rc 0 end.
- A record verb whose store call refuses prints one stderr line, its own function carrying the store's message and code (for example `session.board: error: cannot read key '<unit>/journal' in namespace 'unit' (ERR_STORAGE_READ)`), where it printed the store's own line and then a fixed `the store read failed` or `the store list failed` line, always ERR_STORAGE_READ. The rc is unchanged; the code is now the store's (a store scratch failure under a list reads ERR_STORAGE_WRITE).
- A posix store read failure (an unreadable key file) no longer prints cat's own line naming the absolute storage path through every reading verb; the `store.get` refusal line stands alone.
- storage-fts5 1.2.1: a database file the driver cannot read refuses `cannot read the store` (ERR_STORAGE_READ) and an empty one it cannot lay the schema in `cannot create the store` (ERR_STORAGE_WRITE), neither naming the database's location; a failed value read no longer prints cat's own line naming the driver's scratch.
- The fold progress view and `ctx unit fold <unit> --check` on a fresh plan with no batch no longer print a shell error naming the fold script and its scratch file; they answer rc 0 and rc 1 with an empty stderr.
- `ctx run --diagnose` names its builtin filters by name alone, on one line as the module filters line does, and no longer prints the runtime's filters folder.
- `ctx unit refresh --help` and `-h` print its help table on stdout rc 0, as every other unit and lane verb does; it refused rc 1, taking the flag for a slug.
- The verb library labels a refusal `lane <verb>` only when the running script sits under the drawer's lane module scripts folder, so a workspace whose path holds a `lane/scripts` pair keeps the unit verbs' own labels.
- `ctx rhythm list` matches its answer tags on the tab, so a rhythm whose name begins with skipped or badname lists normally.

Commits in the range: 73d4fc3, e2bd179, 3dd5007, 7eae853, d2baf78 (the parameterized lane create); 797ffe1, f23c802, 180899a (the lane boundary, labels, and load receipt); 2669c35, 032198d, 9d7398f, be90bb3, f59c680, f97492e, fae91d4, 2237d0a (the rhythm module and the boot's rhythm steps); 1ef2b76, b3c358e, 85b66ad, e84af65, a7806ba, af708ef, f76f193 (ctx compose and ctx package); 187be5e, 19868f2, 1455f5e, 686e891, 663dbfd, 4947d8b, 0f48e01 (the lane# shape, ctx unit list, and the surface censuses); 7d07be5 (the warning only after a rc 0 answer); 26ecd38, 69d9d69, 83af80f, 652e3dc, 393613d, 8ec89c8, 599f791, cf0b5fe (the lane surface review fixes); 1ebedcc, 98e0d7f, db5ce65, 672d3dc (the rhythm review fixes); c78594b, 6f316a6, 9ad7309, a2c63ae (the compose and package review fixes); 35dfcd9, d7e2595, 40c8046, b50412d, 9415ecc, 02ca658, 3a8b85b, cb2b397 (the census review fixes); 12b117f, 8da4a09, 18785e8, 70718db, ae2a3d5 (the listing review fixes); dc191f6, a9d7a44, baf3103, 60eb303, bbfff09, 150cd9d, a11d6cc, 9ad69ba, 43ef677, 94ebbb0 (the prose review fixes); 2d02726, 4e33c5f, 11e25e1 (the reference review fixes); 071e615, ad8ced4 (the one line store refusal and storage-fts5 1.2.1); and the release commit.

## [0.69.0] - 2026-11-07

MINOR: the record's home moves to `.contexture/units`, gradually, and the drawer's paths keep one owner each. Every existing record keeps reading through the deprecated fallback root `.contexture/sessions`; a unit moves whole at its first write, inside the store's own write call, so a write stays one store call; `ctx unit migrate` sweeps the rest when the human chooses. `storage.health` probes the namespace it is given under one state table on both drivers, the docs guard reads every declared store root through the storage library, and a governance census holds the record root, the database name, and the lock literals to their owners. storage-fts5 1.2.0, docs-discipline 1.4.0.

### Breaking

- `storage.health` takes the namespace, required: `storage.health <namespace>`. A missing, extra, or malformed argument refuses rc 1 ERR_INVALID_ARGUMENT, an undeclared namespace rc 1 ERR_ENTITY_NOT_FOUND, a declaration the core cannot read rc 2 ERR_STORAGE_READ. The answer describes that namespace's store alone under one state table on both drivers; `ctx unit diagnose` passes `unit`. A custom driver adopts the argument. storage-fts5 1.2.0 and this base move together: with either one older, `ctx unit diagnose` reads storage health error until both are current.
- Changed health answers: fts5 reads ok with the store absent for a database holding no key of the namespace (it read degraded); posix reads error for an unreadable root (a new row) and reports the true presence when unwritable; presence counts the named namespace alone, the fallback root included; no detail names a folder.
- `store-data <namespace>` refuses a second argument rc 1, except the new `--with-fallback`. New forms for custom parsers: `store-data <namespace> --with-fallback` answers a declared fallback root as line 13 (an empty line when none) and the rules from line 14, and `store-data --list` answers every valid declaration, namespace TAB root, with a declared fallback root as a third column. The plain answer is unchanged.
- The record's root is `.contexture/units`; the unit module declares `.contexture/sessions` as its deprecated fallback root. An updating adopter whose ignore file names `.contexture/sessions/` adds the same line for `.contexture/units/` before the next write moves a unit (docs/adoption.md, Updating 9).
- A custom driver that maps a namespace root to files reads the new root alone from the plain store-data answer, so legacy units read as absent until it reads `--with-fallback`; a unit then moves at its first write only if the driver's own write path moves it, else through `ctx unit migrate` (when the driver declares `store.promote`) or by hand.
- The docs nudge's backlog file guard refuses a path inside any other module's store root; docs-discipline 1.4.0 pairs with a base whose library carries `store_roots`, and on an older base the file form refuses rc 2 naming the storage core.

### Added

- The gradual move: the posix store reads a namespace's root first, then its declared fallback root, the root's copy shadowing a key both hold; put and batch write the root; a delete removes the key from both. Its write path (put, delete, batch) moves the written key's top folder from the fallback to the root by one rename under the namespace lock it already holds, so a unit moves whole at its first landing write and `ctx unit record` still makes two reads and one batch; a folder both roots hold refuses the write rc 1 ERR_ENTITY_EXISTS naming the prefix. CLOSED units never move by a write.
- A run whose reads came from the fallback and that ends rc 0 prints once, after its answer: `WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx unit migrate --all moves the rest when the human chooses`. Every unit and lane verb relays it, audit, board, and diagnose among them. The deprecation window is open ended; a later release (the idea `legacy-sunset`) retires the fallback read, the move, and the sweep.
- `ctx unit migrate (<unit> ...|--all)`: the sweep for the units nobody writes, through the optional store token `store.promote` (the posix card declares store and store.promote; the resolver accepts it beside store, store.changelog, and search.schema). It prints `migrated: <n>`, is idempotent, stops at the first unit held in both roots, and under fts5 prints that nothing moves. The unit verb count is 22.
- The library's `store_roots` lists every declared store root (a fallback root on its own line); `fts5` namespace locks follow the posix lock folder rule.
- A governance drawer literal census (`tests/governance/drawer-literals.test.ts`) holds the storage core, the drivers, the engine, the composer, the package overlay, the module roots, and the test TypeScript to the drawer layout's owners; `tests/support/drawer.ts` is the tests' one reader of the record root, the database name, and the lock layout.

### Changed

- storage-fts5 1.1.0 to 1.2.0; docs-discipline 1.3.1 to 1.4.0 (manifest and docs module file together).
- The package installer refuses a package carrying `.contexture/units` or `.contexture/laws` as a core path.
- The fts5 database keeps its name, sessions.db, and never reads either posix root.
- The guides, the unit module and storage READMEs, and the corpus name the new root, the deprecated root, the move, the warning, and the sweep; the posix health detail no longer names the sessions directory.

### Fixed

- The posix driver no longer aborts a writer when USER is unset and the drawer's scratch folder is unwritable.

Commits in the range: 9ee51d8, 41b6c6c, 12c127f, 306319e (the drawer path owners); 4a8125f, 0ec6457 (the record root move); 31720a1 (the updating guide); 0d57f4d, 961572d (the move in the write path and the warning wording); and the release commit.

## [0.68.0] - 2026-11-07

MINOR: the generated law layer moves to the workspace root, and the shipped help, laws, and output say unit where they said session. The composed layer is now `AGENTS.generated.md` beside `AGENTS.md`, `AGENTS.workspace.md`, and `AGENTS.local.md`; the composer removes the layer an older composer left under `.contexture/laws/` at every boot, a temporary branch the idea `legacy-sunset` retires later. The unit and lane verbs, the laws, and the runtime messages name the unit, and the help lines that named the storage driver as the actor of a record operation name the unit module. docs-discipline 1.3.1.

### Breaking

- The generated law layer's path is `AGENTS.generated.md` at the workspace root, no longer `.contexture/laws/AGENTS.generated.md`. A standalone repository replaces its ignore line `.contexture/laws/AGENTS.generated.md` with `/AGENTS.generated.md`; a parent workspace that whitelists `.contexture/` drops its re-ignore line, since its deny by default line keeps a root file ignored; never whitelist an `AGENTS*.md` glob. Make the ignore edit after the update's compose has removed the legacy file (docs/adoption.md, Updating step 9).
- A harness entry point that is a copy of the old loader, rather than a symlink to `AGENTS.md`, still reads `.contexture/laws/AGENTS.generated.md`, which the first compose removes: it now stops at boot instead of booting on a stale layer. Refresh such copies, and any overlay, script, or tool text naming the old path.
- The composer's stderr lines changed: `compose: composed AGENTS.generated.md`, `compose: stale: AGENTS.generated.md`, and `compose: error: cannot write AGENTS.generated.md` (they named the old path); two are new: `compose: removed legacy .contexture/laws/AGENTS.generated.md`, and `compose: error: cannot remove the legacy .contexture/laws/AGENTS.generated.md, the root layer already written` (rc 2).
- The runtime messages say unit: `session-load` reads `unit-load`; `no sessions yet` reads `no units yet`; `no active sessions` reads `no active units`; `# === REF SESSION: <u> (READ-ONLY) ===` reads `# === REF UNIT: <u> (READ-ONLY) ===`; `the active session` reads `the active unit`; `ref sessions READ-ONLY` reads `ref units READ-ONLY`; `to read a reference session` reads `to read a reference unit`; `ERROR: no such session` reads `ERROR: no such unit`; `ERROR: ref session malformed` and `ERROR: duplicate ref session` read `ref unit`; `ERROR: session exists: unit <slug>` reads `ERROR: already exists: unit <slug>`; `ERROR: no unit references session: <u>` reads `ERROR: no unit references <u>`. A script matching the old text needs the new.
- The core law layout changed: `@layout` gains the `AGENTS.generated.md` line and names `.contexture/laws/` the law sources (core.md and the composer). An overlay that replaces `@layout` needs a re-check.

### Changed

- The composer's default mode, whether it rewrote the layer or found it current, removes a legacy `.contexture/laws/AGENTS.generated.md` (a symlink included) with one notice; `--check` never removes it. No fallback read of the old path: the compose rebuilds the layer from its sources.
- The shipped help, the laws, and the module laws name the unit where they named the session: `ctx unit audit` is the unit audit, `ctx unit diagnose` reads storage diagnostics: configuration, storage driver, and storage health, `ctx unit refs` takes `[<unit> ...]`, search, stamp, resolve, and the lane verbs speak of units; the laws read the active unit's live surfaces, the reference units (ref_sessions) read only, every journal entry of the unit, cross-unit, the unit audit, and the subagent's journal and report staying in the unit's record. The kept names stay by ruling: the on-disk root `.contexture/sessions` and `sessions.db`, the `session.*` record operation names, the search entity type `session`, the config keys `session.storage.driver` and `session.storage.database`, the stored field `ref_sessions`, and the `ctx session retired` message. diagnose's posix health detail still names the sessions directory until the storage probe is redesigned.
- Fifteen help lines that said the storage driver composes the slug, injects the anchor, or holds the record rules name the unit module, which does that work under contract 3.
- docs-discipline 1.3.0 to 1.3.1, its manifest and its docs module file together: its laws say retrieval at boot and composed into the generated layer.
- The update and dev loop steps (docs/adoption.md) run the compose right after the copy and the hand deletes, then the payload compare without `-x`: a leftover legacy layer prints as a missed delete, and the live version detection reads the one line `Only in .contexture/laws: AGENTS.generated.md`, on a drawer composed before v0.68.0, as the legacy layer. tests/README.md names the golden regeneration command.
- The guides, the onboarding, and the README tree seat the generated layer at the root, call `.contexture/laws/` the law sources, and say unit where they said session in concept wording.

### Fixed

- A root `AGENTS.generated.md` that is a symbolic link reads as stale under `--check`, and a default run replaces it with the composed file before the legacy cleanup, so the cleanup never leaves the root layer dangling after an rc 0 run.
- The guides no longer call the laws folder the law layer or say everything but the overlays lives in the drawer, and the adoption update step says live units.

Commits in the range: 0048f28 (the generated layer at the root); 241960a, 263b10b (the unit wording and the runtime messages); d57da32, bbc6745, e8e7748 (the review fixes); and the release commit.

## [0.67.0] - 2026-11-07

MINOR: false results ended in both plugins, opaque corpus ids, and rule id coverage. docs-discipline 1.3.0 reads paths git quotes, never lets an untracked corpus read fresh, stages its scratch in the swept per-verb root, previews ctx docs remove, ranks owners across repos, and gives a new corpus entry an opaque id that is never handed out again; ast-doc-graph 1.2.0 drops the rows of removed files, records its repository and source roots, and ends six silent failures; the pre-release set reports every corpus contract rule id covered by a test or reasoned in a tracked table.

### Added

- `ctx docs remove --dry-run` prints the doc it would delete, whole, and writes nothing, as every other write verb previews.
- A new corpus entry's id (a contract rule, a responsibility, a pitfall, a caveat), minted by `ctx docs entry`, `ctx docs pitfall`, or `ctx docs ids`, is opaque: `<slug>-<letter>-<five lowercase letters or digits>` (for example `docs-module-r-k3x9m`), drawn again while the doc holds it, so a removed id is never handed out as the next number. Every numbered id stays valid as written, and `--id` names an id in either form; any other shape refuses naming both. `DOCS_ID_SEED=<whole number>` fixes the draw, the same on every awk; any other value draws as seed 0; unset, each verb call seeds from the system's random device (the process id beside the clock where it cannot be read).
- `ctx ast-doc-graph index --delta --no-reconcile` re-indexes only the named or newer files, keeping the delta's root checks and refusals but removing and adding no other file.
- The pre-release set ends with a rule id coverage report that never fails the run (`tests/support/rules.ts`): per corpus doc, how many contract rule ids a passed test cites in its own title and how many the tracked reasons table (`tests/support/rule-reasons.txt`) explains, every uncovered id, the responsibility and pitfall ids apart, and every unknown id, off-form citation, describe-level citation, and stale or orphan reason; it reads the corpus through `ctx docs query`, reads partial when the run is not the whole set, and skips naming the need where no live drawer exists (`VITEST_CORPUS_ROOT` names another workspace root). Test titles cite the ids they prove in one canonical form, the full id in brackets on the asserting test, numbered or opaque.
- The corpus states contracts the code already kept: the resolver's driver-name precedence, the library's resolver lookup, the store search's exact rule, a store driver call's temps removed on an interrupt (`the-engine-r25` to `the-engine-r28`), the fts5 store's database placement (`plugins-r12`), the rhythm index (`modules-r20`), and the unit's own close and reopen moves (`the-record-r21`); two new structural docs, `docs-module` and `ast-doc-graph`, home their plugins' contracts.
- storage-fts5 tests for the four `storage.health` branches no test reached and for the `storage.database` key placing the store; ast-doc-graph tests for a repository under folders named like the exclusions, and for the TypeScript and docs id lines of both forms.

### Changed

- docs-discipline 1.2.0 to 1.3.0, its manifest and its docs module file together; ast-doc-graph 1.1.0 to 1.2.0.
- Under the files driver an untracked corpus doc rides no gate delta, whether git ignores it or not: a file only untracked docs claim reads UNTRACKED CLAIMANT with the process-owned clean, and a file a tracked doc also claims reads that doc's freshness, so a new doc not yet staged beside a tracked claimant that did not ride reads STALE DOC until git tracks it; the `--since` notice counts the docs git does not track.
- A docs verb dispatched by ctx stages its scratch inside the per-verb root `CTX_SCRATCH_ROOT`, the gate's matrix among them, so a verb killed by SIGKILL leaves nothing the next dispatch does not sweep.
- `ctx docs query --file` reads a workspace doc's paths as given, as the check does (a `workspace/` or `projects/workspace/` prefix is no longer stripped for the workspace repo's docs); without a repo argument it ranks claimants of different repos with the stripped prefix counted, so a child repository's exact source beats a workspace glob.
- An ast-doc-graph full index rebuilds the graph from the files it discovers in its one transaction, records every discovered file, and records the graph's repository root and source scan root (a new `graph_meta` table); the query scans the recorded roots wherever the database lives; a delta whose `--repo-root`, or a given `--src-dir`, differs refuses rc 1 naming both, and a delta scans the recorded source root, so a graph built with `--src-dir` never widens. A repository moved or copied with its graph needs a full index: its deltas refuse, and a moved one's queries print one notice naming the absent root. A graph indexed by an earlier release keeps a guessed root, and its query's refresh removes no file and prints one notice naming the full index that records the root.
- Every ast-doc-graph delta reconciles the graph with the disk first: a file the graph indexed that the disk no longer has is removed, and a discovered file the graph does not hold is added when a folder the graph already covers holds it. Each documentation unit is recorded under its markdown file with a DEFINES edge, so stats count one more DEFINES per unit.
- The full ast-doc-graph docs walk of a repository with no docs folder reads its root outside the index's exclusion folders.
- The guides and the corpus state the docs check's freshness blanket as it runs (an architecture or overview slug freshens its own repo, any riding workspace doc every repo), the gate's quotePath scope, and the coverage report's counts; the reasons table explains `modules-r17`.

### Fixed

- `ctx docs check` and every gate form read a path git quotes (a non-ASCII byte, a quote, a backslash) as its bytes instead of passing it ungoverned; a path holding a control character is left out and named in a `[GATE NOTICE]` or `[CHECK NOTICE]` line.
- An untracked files-driver corpus that git does not ignore no longer reads FRESH under the gate.
- The `ctx docs write` help no longer promises a warning for a header field past line 12; it names the header lines the check and the query read.
- A negative or non-finite `DOCS_ID_SEED` no longer sticks the id draw on one token, where `ctx docs ids` or a doc's second new entry never returned.
- ast-doc-graph: a rule or pitfall block before any `@doc` line is skipped with one warning naming the file instead of failing the whole index; a repository with no markdown indexes rc 0; an unknown query subcommand refuses rc 1 naming the known ones; a failed inline delta prints one stderr line and the query answers from the graph as it stands; a full index without `--clean` no longer repeats search rows, nor does one run for a name a source declares twice; the sqlite3 fallback delta keeps the derived edges, applies the schema, and reads a graph past 1 MB whole; a deleted, renamed, or moved source or corpus doc no longer keeps its rows until `--clean`, a doc whose header slug differs from its file name included; a delta removing or adding thousands of files no longer fails on the command line length; a database kept outside its repository no longer loses rows through the query's refresh.
- The ast-doc-graph README names bash among the needs, says the opaque id line is skipped like the numbered one, and its walk and pilot outputs count the per-unit DEFINES edges; the docs-discipline README walk stages the storage core, so its commands run as written; the storage-fts5 README's schema test row names its tests; the resolver's planted card test rows each name their card and call.

Commits in the range: 40ed1f4, 0a4c11f (the guides); 7ed68a6, 06a7c9d, 30f8bc8, a5dd84a, e1b946f, e1a5dc1, d46cf09, f9c853d, 67fe023, f3bebcd, e83d05a, f10405f, 812e064, b170258, 1411472, 1533919, 4b20fec, d691c59 (the coverage report and the tags); 7317d28, 43eb958, b52808b, 20d8d27, 9423543, 7066dcb, cc075da (the docs-discipline fixes); 8a6c6c8, fa670e6, a6dc4ea, 4f6ea3b, 40c7085 (the workspace strip and the opaque ids); f55dbd5, 2bb5db8, 9140856, bdf72c5, 0fd962a, 88e0a12, 360ee2a, 35b6740, 0b77066 (the ast-doc-graph fixes and the removed files); 3ca274c, ea8b015, fbc4c1f, e24883e (the plugin tags); 466e1f7, 17058d3, c1a3707, 23b9acb, 3a6797a (the residue); fc6749b, 79248d6, 96a73bb, 3c5b5f2, becc496, 2c9bac9, ebcb035, abe52eb, 2a0853f, 3b401b1, b75913e (the two reviews); 401779f, 4fa736d, 4a6a3f9, 801f706, e256cad (the recorded roots and the two new rules); f3afd1f, 867be44, 3097739, f0ce81d, a5cd1ab (the last review); and the release commit.

## [0.66.0] - 2026-11-06

MINOR: the ast-doc-graph cluster, ast-doc-graph 1.1.0. The index runs only inside a contexture drawer and stages its streams in one per-run folder removed at exit, `AST_DOC_GRAPH_TYPESCRIPT` names the TypeScript compiler API the extractor parses with and an index with none reachable refuses naming each typescript it found, the entry points run as the script by their real paths, and the caller's PATH chooses the runner.

### Added

- `AST_DOC_GRAPH_TYPESCRIPT` names the TypeScript compiler API ast-doc-graph parses with: a TypeScript 5 or 6 package folder or its entry file. When set it is the only candidate, and one that loads no package or carries no compiler API refuses naming the variable and what it found. Unset (or empty), the extractor takes its own Node resolution, then the target repository's. The extractor stays on a TypeScript 5 or 6 compiler API whatever the target uses, since TypeScript 7 exposes none, and the plugin installs none.
- The ast-doc-graph tests prove the compiler API resolution over a committed TypeScript 7 stub package, with no install. A static census guards the module tree: no PATH edit (an appended PATH included), no sibling-project glob, no pre-extension-root path, no absolute /tmp path (a shell default-value fallback such as `${TMPDIR:-/tmp}` included), each rule null-checked by its planted lines.

### Changed

- ast-doc-graph 1.0.1 to 1.1.0.
- The ast-doc-graph index runs only inside a contexture drawer: the workspace when ctx dispatches it (`CTX_ROOT`, which must hold a `.contexture` folder), else a repository root that holds its own `.contexture` folder. Outside one it refuses rc 1 before any write. A direct run against a repository without `.contexture` now refuses where it used to stage under the system temp folder (a behavior change). The query verb keeps reading any database it is given, and its micro-sync still discards the index's exit code.
- The index stages its intermediate streams in one per-run folder inside the verb's scratch (`CTX_SCRATCH_ROOT`, never the root itself, else the drawer's `.contexture/tmp`), removed at exit, hangup, interrupt, and termination; a folder it cannot make refuses rc 2. The persistent `.contexture/cache/ast-doc-graph` folder and its ignore rule are gone. `--cache-dir` stays a caller-owned folder, emptied only by `--clean`.
- The launchers no longer prepend `/opt/homebrew/bin` to PATH, so the caller's PATH chooses node. They extend the caller's `NODE_OPTIONS` instead of replacing it, and silence Node's experimental warning on the type-stripping run.
- With no TypeScript compiler API reachable, the index refuses rc 1 naming each typescript it found with its version and path, the variable, and the need for a TypeScript 5 or 6, and writes nothing. Before, the message listed every target file with a stack.

### Fixed

- The ast-doc-graph entry points run as the script when the module is reached through a symbolic link or sits under a folder whose name holds a space or a non-ASCII character. Before, the index exited rc 0 with no output and an empty graph.db.
- A full ast-doc-graph index makes the database folder only when the loader runs, so a refusal or failure before it (no compiler API, no runner) leaves a `--db` inside an absent folder unmade; a delta on an absent database refuses without making its folder.
- The ast-doc-graph module names its extension root: the extractor header comments and the spec's invariant, and the loader's working-folder schema fallback is gone.
- The launchers drop a sibling-project tsx probe whose quoted glob never expanded.

Commits in the range: 0f7318e (the extension root, ast-doc-graph 1.1.0), 1347fc4 (the sibling probe), d578f62 (the real-path entry guard), 099f8e7 (the caller's PATH, NODE_OPTIONS), 53da21c (the drawer and the per-run scratch), a2170e6 (AST_DOC_GRAPH_TYPESCRIPT and the refusal), 150a35a (the drawer tmp made when absent), e374e38 (the census reads an appended PATH and a default-value /tmp fallback), 6e67b2f (the database folder made only when the loader runs), 88fd725 (the in-process refusal names its need), 43f36ca (the module README paragraph rewrapped), and the release commit.

## [0.65.0] - 2026-11-06

MINOR: the docs-discipline cluster, docs-discipline 1.2.0. The close gate proves a committed range and names the limits of its delta, the check governs awk engines and shebang scripts, anchors its doc touch, and reads every dead source, the owner lookup names the most specific owner by the check's own glob rule, `ctx docs entry` sets a component's kind, and a single-module package's module version is held to its manifest's.

### Added

- `ctx docs gate --since=<rev>`: the close gate proves a committed range: the workspace root's repository from `<rev>` to the working tree plus its untracked files, the child repositories keeping their working delta, and the corpus half by driver (the same git delta for a tracked corpus, `ctx docs changes --since=<rev>` under a store driver). It joins the default form alone; an unknown revision, an empty one, another argument beside it, or a root outside a repository with a commit refuses rc 1.
- The gate names the limits of its delta in `[GATE NOTICE]` lines on stderr: an empty delta on a clean tree (pointing at `--since`), an empty range, the child repositories `--since` leaves on their working delta, and a files-driver corpus that git ignores under `--since`; stdout and the exit code stay the check's.
- `ctx docs check` and `ctx docs gate` govern awk engines (`.awk` joins the code extensions) and every extensionless script whose first line is a shebang (`#!`), read by the verb over its staged delta under the workspace root, never by the engine. An extensionless file without a shebang stays out, and a path the verb does not read (deleted, absent, a folder such as a submodule or an embedded repository's `<dir>/` line, a symbolic link) is governed only when a header source lists it exactly. A delta that read CLEAN can now read UNCOVERED or STALE DOC for such scripts: a wider governed set for every adopter.
- The docs-discipline flag collision check (`tests/flag-collision.awk`): every grammar field named like a value control stays settable through each field verb that does not take that control, the by-design id pairs of `entry` and `pitfall` allowed, null-checked by four plants.
- The governance single-module lockstep: a catalog package whose manifest declares one module part, and whose module file carries a version line, holds the two versions equal; a versionless module file is exempt.

### Changed

- docs-discipline 1.1.1 to 1.2.0, its manifest and its docs module file together.
- `ctx docs query --file` names the most specific owner by the check's own glob rule: a doc claims the path when a header source equals it or matches it as a glob (the substring and raw-prefix matches are gone, so a path that merely holds a source has no owner), and among several claimants the answer is the doc whose best claiming source has the longest literal part before its first wildcard, then the fewest wildcards, then the earlier doc in corpus order; the answer's shape and exit codes are unchanged.
- The check and query engines share one header-source glob definition (the docs module's `docs-glob.awk`), loaded ahead of either engine; the check verb runs its engine on the awk the PATH names instead of the engine's `/usr/bin/awk` shebang. The check verb and every gate form stage their delta in the module scratch and the engine reads it by name, never from its own stdin.
- A value control flag a field verb does not take is read as a field flag: on `ctx docs entry`, `header`, `new`, `pitfall`, and `rule`, any of `--after`, `--id`, `--kind`, `--old`, `--new`, `--count`, and `--stdin` the verb does not take (such as `header --kind`, `header --stdin`, `new --id`, `rule --id`) now refuses through the edit engine as an unknown field (`ERR_SCHEMA_VIOLATION`) instead of an unknown option (`ERR_INVALID_ARGUMENT`), rc 1 either way.
- The files-driver wording: git carries the corpus only where the workspace tracks it (the gate and changes help, the changes refusal, the docs-drift rhythm, the plugin README, and the conventions seed's docs/drift anti).
- The ownership limits of a clean check (glob coverage over the header sources, the files-driver blanket) documented in the docs module README, the plugin README's Limits, and the close gate step; the check's output unchanged.

### Fixed

- `ctx docs entry` sets a components entry's kind through `--kind`, on a new component and an existing one (it refused as an unknown option, so a component kind needed `--stdin=kind`); `ctx docs new` keeps `--kind` as the doc kind.
- `ctx docs check` counts a doc touch only at the corpus logical address `docs/<repo>/<slug>.md` at the start of a delta path: a code path that merely ends in that shape (a package seed, a test sample, a child repository's own guide under its prefix) no longer reads FRESH under a store's change log nor triggers the files-driver workspace blanket (a verdict change).
- `ctx docs check` reads a deleted file's dead source from every source of its doc: a file listed exactly after a broader glob of the same doc (sources `[src/**, src/old.sh]`) read no DEAD SOURCE, so a doc that rode the delta while still listing the deleted file read CLEAN rc 0 (a verdict change).
- Two guide sentences: the plugin anatomy's overlay fragment line no longer calls them seeds, and the golden regeneration names the release version stamp, which no plugin bump moves.

Commits in the range: c80afce (ctx docs entry --kind, docs-discipline 1.2.0), db5fb57 (the single-module lockstep, two guide sentences), b1d2f87 (gate --since, the staged delta, the gate notices), c9aad8e (the anchored doc touch), f7c6720 (the governed set: awk and shebang scripts), 4041c7f (the owner rule and docs-glob.awk), 10ec357 (every source reads a dead source), 0bac05f (a symbolic link is never vouched), 6a79d31 (the ignored-corpus count no longer overwrites --count), and the release commit.

## [0.64.2] - 2026-11-06

PATCH: the plugin version rule. A release that changes a plugin's payload now bumps that plugin's manifest version, a governance check holds the rule over the staged payload, and the three plugins whose payloads moved without a bump catch up.

### Added

- The governance plugin-versions check (`tests/governance/plugin-versions.test.ts`). It reads the index against the nearest release tag: a plugin whose version is unchanged reads red, naming the plugin, the tag that first shipped that version, and the changed paths, when its payload differs from that tag. The payload is its `.contexture` tree plus every literal package-root path its payload scripts read (the part hooks and every script they run). A changed version must be a greater x.y.z. The release that first shipped a version is found by the version line's value, so a touch that keeps the value moves nothing, and the version line is read as the installer reads it. The check runs in every governance run; a shallow clone, or no reachable release tag, skips it naming the need and fails the pre-release set. It is null-checked by a package root census with planted lines and by a sandbox repository walking the ship breath states.

### Changed

- storage-fts5 1.0.0 to 1.1.0: its payload changed in v0.61.0 (the contract 3 store-only card and fts5 schema 5, the break that release named, held to MINOR), v0.63.0, v0.64.0, and v0.64.1 while its manifest stayed 1.0.0.
- ast-doc-graph 1.0.0 to 1.0.1: its payload changed in v0.60.1 and v0.64.0 (the discovery exclusions fix, the CLI guard refactor, the module README) while its manifest stayed 1.0.0.
- docs-discipline 1.1.0 to 1.1.1, the manifest and the docs module file together: the docs module README changed in v0.64.0.
- A release that changes a plugin's payload (its installed `.contexture` tree, plus any package-root file a part hook applies at install) bumps that plugin's manifest version by the version rule: `AGENTS.workspace.md` gains the @git plugin versions clause, and `docs/plugins.md`, `docs/modules.md`, the `README.md` dev loop, and `tests/README.md` state the rule.
- `docs/adoption.md` Updating gains a package step: compare each install record's version with the target catalog manifest's, and refresh and re-install a package whose version moved, on the human's go.
- The changed-files map selects the governance project for a plugin manifest or payload change, so `bun run test:changed` runs the version check.
- The governance git and repository top helpers move into the shared walk helpers.

### Fixed

- `docs/plugins.md` and `docs/modules.md` said the docs conventions seed never installs; the docs module's install part hook writes it into a corpus that holds no conventions doc on a first install, and the guides now say so.

The storage-fts5 bump that v0.64.1 deferred lands here, with the rule and the check that enforce it.

Commits in the range: 13eae5e (the governance git helpers move), 0eaf15d (the plugin versions check, red on three plugins), 5c5f139 (the three bumps), 75331c2 (a plugin payload change selects governance), 736b4fc (the guides: the version rule, the adopter's package step, the seed), 52bd8c3 (the @git plugin versions clause), 45f826a (a read behind the empty default guard is counted), 5a4c100 (the census reads every payload script), a27ca04 (a touch of the version line keeps its first release), da5befd (the version line read as the installer reads it), and the release commit.

## [0.64.1] - 2026-11-06

PATCH: storage correctness and the guides as built. Storage writes that answered success on a failed scratch write now refuse, an interrupted store call leaves no scratch, the resolver refuses a missing driver whatever its cache holds, and the engine guide describes the storage contract as it is built.

### Fixed

- A batch whose manifest append failed after its first action answered rc 0 and counted every action while it committed only the first, on posix and fts5. The same unchecked writes into a call's fresh scratch let a posix batch lose an undo step, `session.create` overwrite an existing unit, `task.add` write a backlog holding only the new task, a write lose a line of its batch payload, and `store.list` answer short, each at rc 0. Every such write in the unit data script and both drivers now goes through a checked, silent helper (`scratch_new` and `scratch_add` in the drivers, `u_new` and `u_put` in the data script) and refuses rc 2 `ERR_STORAGE_WRITE`; the fts5 transaction scripts are built as one checked chain, so none reaches sqlite3 without its `COMMIT`, and fts5 `store.get` refuses a short value write.
- A batch value or payload that cannot be staged refuses rc 2 `ERR_STORAGE_WRITE` naming its action and key, where it refused rc 1 as "malformed base64 value"; bad base64 still refuses rc 1 `ERR_INVALID_ARGUMENT`.
- The resolver's `require` and `has` refuse a missing driver rc 2 `ERR_DRIVER_NOT_FOUND` even with a fresh cached verdict: the driver is checked before the cache, and a verdict stands only while its driver exists, since a bash or ksh sh reads `-nt` as true against a missing file.
- An interrupted store call (HUP, INT, TERM) removes its store-data scratch file and every read's temp files (posix list, scan, and search; fts5 list), as the engine guide states.
- A write into a folder the call just made fails with its one refusal line: the lock pid writes, `batch_decode`, the fts5 listings, and the data script's payload, sizes, and lane document writes take the grouped redirect form, so the shell's own redirect error no longer prints beside the refusal.

### Changed

- `docs/the-engine.md` describes contract 3 as built (the unit module implements the record rules once over the store; the drivers are store-only), states that the lock wait is a poll, not a queue, with the 60 s bound accepted, and that a cached verdict holds only while its driver exists; `README.md`'s command rows and `docs/units-and-lanes.md` follow, and the storage-fts5 READMEs and the driver's store comment describe schema 5.
- `docs/adoption.md` deletes the payload paths removed since the version actually live in the drawer, not since the previous tag, and names the payload compare (one `diff -rq` of `base/.contexture` against the drawer).
- The K and KR-c storage fault tests signal only once their writer is seen reading the planted lock (`catShim`), and new store-faults and storage-faults cases plant each failure above, each red on the code before it.
- The fold verb runs its seven awk programs from `lib/fold-*.awk` in the unit module instead of writing them into scratch on every call: the same programs byte for byte, seven processes and scratch writes fewer per call, and a fold call answers as before.

The storage-fts5 payload changed in this range (its driver, its READMEs) while its manifest stays 1.0.0; the rule that a payload change bumps the manifest lands with the docs-plugins unit's plugin-version-bumps.

Commits in the range: a55eb51 (the lock wait is a poll, not a queue), f527db0 (K and KR-c wait on the planted lock), 7ee4ca1 (the apply deletes from the live version; the payload compare), de8a103 (the engine guide states contract 3 as built), 0a323ec (the fts5 README and the lane guide follow), b27da11 (a fresh folder write keeps its one refusal line), 8872853 (an interrupted call removes its store-data file), a6cd5a6 (the fts5 driver comment for schema 5), 01981fb (a failed scratch write refuses rc 2), 0ceee65 (an unstageable value refuses as a write), aab21d4 (require and has refuse a missing driver), ad5de20 (an interrupted read removes its temps), ed08798 (the fold programs from lib files), and the release commit.

## [0.64.0] - 2026-11-06

MINOR: the test suite on vitest. The shell suites and their runners give way to TypeScript vitest projects under `tests/` that run the shipped product as child processes (sh and the system awk, staged from `base/` and `plugins/` exactly as shipped), one project per area plus each plugin's own project by convention; the logic is tested once, on posix, each driver once, against the store contract, and the files run in parallel. The release gate falls from 1897 s (the v0.62.0 shell gate) to 152 s (1509 tests passed, 5 skipped, on 8 workers), the unit module area runs in 97 s, and one test in seconds. The port and its measurements proved seven product defects, fixed here, and the lock wait is sized by measurement. Naming the breaks: every shell suite and both runners (`tests/run.sh`, `tests/fast.sh`) are gone, with `GATE_JOBS` and `GATE_SUITE_TIMEOUT`; the release gate is `bun run test:prerelease` from `tests/`, which needs the dev dependencies under `tests/` (vitest, typescript, @types/node, installed with bun from the tracked `bun.lock`: `bun install --frozen-lockfile`) and sqlite3 with FTS5; a writer facing a live lock holder now waits a 60 s floor before `ERR_STORAGE_LOCKED` (5 s before), and the refusal reads `(60 s timeout)`; the unit lock folder moves from `.contexture/tmp/locks/<unit>.lock` to `.contexture/tmp/locks/unit/<unit>.lock`, so a stale old-layout lock folder is ignored and can be removed by hand, and a writer of an earlier version and one of this version do not exclude each other on the same unit while both run at once. The release also repairs the loader and core law headers that v0.63.0 left at v0.62.0.

### Added

- The test tooling in `tests/`: `package.json` (bun as the installer, `bun.lock` tracked, `node_modules/` ignored; the exact dev dependencies vitest 5.1.0, typescript 6.0.3, and @types/node 22.20.5), `vitest.config.mts` (one project per area, every `plugins/<name>/tests/` holding a test file a project of its own by convention, `maxWorkers` at half the cores by measurement, 16 tests in flight per file), `tsconfig.json` (`bun run typecheck`), and the shared helpers in `tests/support/` (the stage of `base/` as shipped, copy-only seeded snapshots and lazy snapshot chains, every child with an explicit env as its own process group stopped whole at its own timeout and swept after each file, the record and verb wires, the lock plants with the sleep shim, the store and fuzz helpers, the changed-files map, the timing reporter).
- The projects: `harness`, `drivers`, `unit-record`, `unit-verbs`, `governance`, `filters`, `engine`, `hooks`, `laws`, `packages`, `base`, `integration`, the pre-release `sqlite-smoke`, and the plugin projects `storage-fts5`, `toolchain-filters`, `docs-discipline`, and `ast-doc-graph`: 1,514 tests in the release gate.
- The commands: `bun run test` (every default project), `bun run test:prerelease` (the release gate: every project, sqlite3 with FTS5 required, so no fts5 case, fault, fuzz, or bypass guard can skip), `bun run test:<project>`, the area groups `test:unit`, `test:drivers`, and `test:drivers:posix`, `bun run test:changed [<ref>]` (the projects the changed paths select through a static path table the governance `areas` census keeps complete), and one test by name (`bun run test:<project> <file> -t "<name>"`).
- The run reports: `tests/.reports/last.json` (every test's state, duration, and failure) and `timing.json`, with a timing summary at the end of each run.
- The guards that replace the dual-driver logic runs: the governance store-bypass check (every module line naming the store, a driver, the resolver's answer, sqlite3, or the lock area matches an exact allow-list; three planted bypasses read red) and the pre-release SQLite smoke set (every command family under fts5; a planted bypassing verb reads red).
- New proofs the shell suites never ran: the verb-to-store chain once per artifact family; the record engine held equal to the data script for all 36 dispatched functions; the differential store fuzzer's unit-shaped profile; the lock waits through the shipped scripts; the hook runner's direct seam; the ast-doc-graph pipeline, delta, and freshness check over a committed mini repository; the 13 toolchain filter cases a stale path skipped; a planted failure and a planted hang ending red with no process left behind.
- `tests/README.md` "Writing a test": the shape to start from and the rules the port settled.

### Changed

- The lock wait: the unit lock and both drivers' namespace locks wait 600 polls 0.1 s apart (60 s of sleep; a sleep that refuses a fraction sleeps 1 s and counts ten polls) before refusing a live holder, sized so six writers queued on a 1 MB unit under load still land (the shipped 5 s refused writers in 8 of 8 measured queue runs); the refusal message reads `(60 s timeout)`.
- The unit lock folder moves from `.contexture/tmp/locks/<unit>.lock` to `.contexture/tmp/locks/unit/<unit>.lock`, beside the drivers' flat `store-<namespace>.lock` entries, so the unit locks and the namespace locks never share a folder whatever a unit is named. Naming the break: a stale old-layout lock folder a killed writer of an earlier version left is ignored and can be removed by hand, and a writer of an earlier version and one of this version do not exclude each other on the same unit while both run at once.
- The workspace overlay's test-scope and ship breath, `tests/README.md`, `README.md`, `docs/modules.md`, `docs/plugins.md`, `docs/the-engine.md`, and the storage core, docs-discipline, and storage-fts5 READMEs describe the vitest suite: the change's project during the work, the release gate before a release only, no container matrix (the governance awk census guards the portability trap), and no stale suite, runner, case id, or session wording on their test text.
- ast-doc-graph's loader and TypeScript extractor run their command line only when executed as the script, so the tests import them.

### Removed

- Every shell suite: `tests/` (filter, ctx, hook, law, module, governance, session, unit-data, record-audit, storage-compliance, store-compliance, store-fuzz, record-fuzz, base-only, and the unrunnable v0.54 parity harness), `tests/lib/` (`content.awk`, `jflat.awk`, `plant.sh`; `awkrepl.awk` moves to `tests/governance/`), the worked package's `run.sh`, and the plugin suites (storage-fts5's five, docs-discipline's six, ast-doc-graph's three, its pilot harness among them).
- The runners `tests/run.sh` and `tests/fast.sh` with `GATE_JOBS`, `GATE_SUITE_TIMEOUT`, the fixed print order, and the exit 77 skip.

### Fixed

- A writer interrupted while it waits for a namespace lock no longer removes the live holder's lock: `store_lock` keeps the path local and marks the lock held only once `mkdir` takes it (both drivers), so mutual exclusion holds.
- A batch payload line refused inside an action (a duplicate `key=`, `head=`, or `value_b64=` line, or an unknown payload line) names its 1-based action, where it named the one before (both drivers).
- The driver resolver adds nothing to stderr when its verdict folder is unwritable, at dispatch and at require.
- A failed package install rolls back the folders it made (and only those), the staging failures included, so a failed fresh install leaves the tree as it found it and its retry proceeds.
- ast-doc-graph's discovery and freshness check match their exclusions inside the scanned root only, so a repository under a `.contexture`, `tests`, or `.worktrees` folder indexes its TypeScript and sees its dirty files.
- A unit named `store-unit` can be written: its unit lock was the record store's namespace lock, so every write waited out the 60 s and refused `ERR_STORAGE_LOCKED`; a unit named after another namespace lock (`store-docs`) no longer contends with that namespace's writes.
- `storage.health` (`ctx unit diagnose`) reports `locked` on either driver while a write holds the record store lock: the posix driver read a path nothing creates, and the fts5 driver had no locked state.

Commits in the range: 3829789 (the test tooling package), 2f16ab0 (the projects config and the per-run sandbox root), fae3071 (the shared helpers), 4313c06 (one smoke test per invocation kind), c9b5805 (the harness guide), f59c574 (the 60 s lock wait in all three locks), 6103e12 (the lock wait helpers and the drivers project), 451ff4a (the storage-fts5 project home and its resolution probe), 3cb63b0 (the storage core readers), d3a1a54 (the store contract over both drivers), 427c2f8 (the posix store on disk and the write faults), 1746569 (the namespace lock hold, release, and interrupts), 64392b1 (the storage-fts5 suite ported), 02eb81f (the differential store fuzzer with its unit-shaped profile), 86edbac (the v0.54 parity harness retired), 73835a9 (the driver projects guide), b50589f (the module-facing library), 0533a32 (the driver resolver), 1850dc0 (the posix-only driver filter), e60b34f (the store suites retired, the runners re-pointed), 153aa76 (the namespace lock waiter fix), c17f54d (its pin flipped), e8a3ef6 (the batch action number fix), bb8f239 (its pins flipped), 520d5d9 (the resolver stderr fix), a0a1c9a (its pin flipped and the require verdict write), 505cb2d (the record compliance cases over the snapshot chain), 8b7fa47 (the engine, the views, the search rules, the audit classes, and the module data cases), 9aa8893 (the chain built through the engine), 18ae512 (the record suites retired), 72a68ee (the record project order), 2114f51 (the unit-verbs project), 2b16316 (the task and record families), 81fad12 (the finding, search, and resolve families), db64501 (the lane family), fb342ab (the load, board and audit, refresh, and standalone families), 4d3a0d6 (diagnose, units, refs-to, and the input matrices), b572973 (the REF shape and byte rules), a7dd521 (the quote rule, the messages, the layout, and the static checks), 14782a9 (the fold protocol), 7e47e9b (the fold surface and its defect classes), 19fc795 (the storage faults and the concurrency probe), b10d45c (the session suite retired), 6a06ec7 (the governance checks and the store-bypass check), 3f72a80 (the filter pairs and mechanics), 0e38205 (the law compose tests), c6e03e4 (the package overlay tests and the worked example), ce7f4c2 (the engine and hook tests), 5cc42ca (one sandbox per capture test), d9e7d3c (the governance shell suite retired), 01608a2 (typescript 6.0.3), 32c1aa3 (the docs engines alone), 3e32d18 (the docs verbs end to end), fbc3ad9 (the docs store mode cases on fts5), ad75148 (the docs shell suites retired), 068dfd6 (the ast-doc-graph script guards), 3538237 (the ast-doc-graph discovery fix), 65b7079 (the ast-doc-graph project), 77dc007 (the ast-doc-graph shell suites retired), 482e604 (the installer rollback folders fix), edabcc1 (the base project), 2e1a7db (the integration project), a96dda9 (the SQLite smoke set), 0ed0dac (the base-only suite retired), 3501d77 (the process-group stop of a hung call), 5461854 (the package commands replace the shell runners), f40d013 (the worker count, the timeouts, and the lock-wait bound by measurement), 19ca082 (the store-locks TERM timing), 9524194 (the KR-a holder killed with its group), 8491880 (the awk census exclusions inside the repository), 1de583f (the test writing guide), f83a558 (the guides' stale suite and session wording), 333e35c (the unit locks in their own folder), c463c81 (the two lock families proven apart), 46f9d42 (the storage health locked state on both drivers), 9f24ea3 (its proof), and the release commit.

## [0.63.0] - 2026-11-05

MINOR: the derived pointer and the record speed. The state stops storing `next_action`: the next move derives from the backlog at presentation time, so it cannot go stale. `ctx unit active` shows the derived next task per unit without a journal scan. Naming the break: the State artifact loses `next_action`, `ctx unit next` and `task start --pointer` retire, and the audit's IN_PROGRESS-cross-check drops.

### Added

- The derived next: `ctx unit active` prints `next: <slug> (<status>)` per ACTIVE unit (the first exact IN_PROGRESS, else the first non-DONE task in backlog order), with the no-work forms (`next: none (empty backlog)`, `next: none (no open task)`) and the missing-backlog warning; the load states the reader rule and adds nothing, since the backlog page carries the tasks.
- `session.active`: one data-script call over every state plus each ACTIVE unit's backlog; no journal fetch.

### Changed

- The record speed: the batch parser's quadratic long-line strips (the suffix CR strip 12.4 s on a 1.24 MB line) become a quote-strip, `record` 15.1 s to 1.4 s (10.9x) byte-identical, 5/5 concurrent records rc0; the store-data reader runs in two awk passes (15x, 62/62 differential fixtures); engine discovery reads headers in-process (about 69 percent off a missing-module call); `store.list` escapes its keys in one pass (16x).
- `ctx unit active`: 76 s to 9.5 s; `last_event` and the threads count leave the output, the journal scan is gone.
- An open task is any status but not DONE, exactly the board's rule; an unknown legacy status now derives instead of reading as no open task; `task.drop` protects any IN_PROGRESS task.
- The state's legacy `next_action` is ignored by the record reads and exact search and erased by the next state write; a ranked backend may still match its raw document until that write.

### Removed

- `next_action` from the State schema; `ctx unit next` (the replacement line names the derived view); `task start --pointer`; the audit's IN_PROGRESS-absent-from-state check; `last_event` and the thread count from `active`.

## [0.62.0] - 2026-11-04

MINOR: the law compose lands. The base is a loader; the law layer is composed from the core source, the installed modules' fragments, and the preambles at install and boot, and the workspace and local overlays chain after it. The generated layer is gitignored. The docs laws move into the docs module, the lane laws gain the boundary-warning, and the workspace overlay keeps its own five laws.

### Added

- The core law source `base/.contexture/laws/core.md` (the 15-block skeleton in order) and the composer `base/.contexture/laws/compose` (a POSIX sh/awk script; the effective module set plus the standalone law parts; the module preambles after `@layout`; the custom sections after `@update`; the deterministic cksum header; the checks: determinism, an intact core, the unique slugs across the generated and both overlays, each module once, the version and hash; the refusals).
- The loader `base/AGENTS.md` (856 B): compose or verify, the absent-payload refusal, the generated whole, then the workspace and local overlays.
- The boot and install triggers: the loader's first instruction, the adoption copy and ONBOARDING compose, and the installer/uninstaller recompose after the law set changes.
- The tests: `tests/law-tests.sh` 212 assertions (the loader, the boot, the docs and lane laws, the base-only golden, the installer recompose, the plants), the 19th gate job, and the fast `law` area.

### Changed

- The docs module's laws file carries the generalized corpus-untracked plus its layout, boot, and close clauses; the docs module and package versions are 1.1.0.
- The lane module's laws gain the boundary-warning; the docs plugin overlay is retired.
- The workspace overlay loses the eight docs laws, the docs and lane clauses, and the storage line, keeping the five workspace laws (installs, background-subagents, docs-sync, workspace-tmp, test-scope), the corpus-untracked-here, the ideas rule, and the release rules.
- The every-turn AGENTS stack drops from 34,994 B to the 856 B loader; the boot whole is about 36.7 KB with the docs module.
- The payload declaration gains `laws`.

## [0.61.1] - 2026-11-04

PATCH: the unit module release's records and the header repair. The v0.61.0 tag carries the unit module, the clean cut to `ctx unit`, the contract 3 store-only drivers, and the fast test gate; its changelog section was omitted and its header left at v0.60.2. The v0.61.0 breaks, named here: a record-only driver refuses under contract 3; `ctx session` retires in favor of `ctx unit`; the fts5 store re-enters a fresh schema 5.

### Added

- The unit module at `base/.contexture/modules/unit`: the 35 record operations over the store's get, put, list, batch, and the extended search; the canonical render; the canonical refs resolved publicly through `ctx unit resolve` and `data_get`; the active listing; the 12 document-set rules; the legacy parse and the file-pointer exemption.
- The contract 3 store-only desk: the seven store names in order, the record-only refusal, the fts5 schema 5, the capability and health as driver methods.
- The clean cut: `ctx unit` with the 22 verbs, the base and root AGENTS at `ctx unit`, the docs and corpus reconciled, the session module retired.
- The fast test gate: `GATE_JOBS=5` parallel jobs with the early-red notice, the data-script cost cut (the exact-key reads, the one-state load; the dbg-anchor load 1.546 s to 0.759 s, the 66-case posix 632 s to 453 s), the duplicate suites removed (the base-only nested compliance and the storage-fts5 test-driver), the record fuzzer, and the flakes hardened (the midnight dates derived from the artifacts, the lock retries, the KR tree kill).

### Changed

- The payload declaration gains `modules/unit` in place of `modules/session`; the governance and base-only checks follow.
- The gate's timeout is 3600 s for the data mode; the fast loop runs the smoke, the unit-data half, or the affected suite.

## [0.60.2] - 2026-11-03

PATCH: the core record-shape templates retire. The break: `base/.contexture/templates/` and its seven files leave the payload, so an adopter on v0.60.1 or earlier deletes `.contexture/templates` from the live drawer by hand; nothing at runtime read them, since the verbs write the shapes and the audit parses them. The release also repairs the AGENTS.md header that v0.60.1 left at v0.60.0.

### Added

- The exact recipe and report block grammar in `docs/units-and-lanes.md`, beside the content contract: the replacement home for the two documents the lane verbs store and return raw, with no parser enforcing their shape.

### Changed

- The payload declaration drops `,templates` in `README.md`, `docs/adoption.md`, `docs/the-engine.md`, `docs/workspace/operations.md`, and `docs/workspace/system-map.md`, the last brought to the full canonical set with `package-install` and `package-uninstall`.
- The engine page's templates section becomes the artifact shapes, pointing at `@record`, `docs/the-record.md`, `docs/units-and-lanes.md`, and `docs/overlays.md`; `docs/overlays.md` states the inline block is the whole grammar; the README and drawer-layout tree rows drop.
- The corpus reconciles through the `ctx docs` verbs: the record page's sources and its grammar claim, the system map's record stack, sources, payload, and grammar wording, and the module page's part-type list.

### Removed

- `base/.contexture/templates/` and its seven files: `backlog.md`, `journal.md`, `knowledge.md`, `overlay.md`, `recipe.md`, `report.md`, and `state.md`.
- The governance suite's template glob loop and its payload assertion's `,templates`; the package installer's core-path case entry for `templates` (the generic outside-root refusal still covers the path).

### Fixed

- `base/AGENTS.md` and the root `AGENTS.md` header read v0.60.2; v0.60.1 shipped without bumping the header, so the installed-version read stayed at v0.60.0.

## [0.60.1] - 2026-11-02

PATCH: the templates part retires and the record resolves installed rhythms. The break: a package manifest's `templates` part is now an unknown part type and refuses, and there is no shared templates folder; an internal asset rides inside its module. The rhythm fix resolves a RHYTHM stamp against the workspace rhythms root, then the extension rhythms root, and the docs-discipline package stops shipping work.md (starter-rhythms owns it).

### Added

- The docs module's grammar asset `scripts/doc.grammar`, private to the module; the write verbs and the audit resolve it beside the module, and no shared template is read.
- The interface rule in the module and plugin guides: the ctx interface is the only user/agent-facing surface, anything not served there stays module-private inside the extension folder, and no standard shared templates part or folder exists.
- The record's RHYTHM stamp resolves both rhythm roots, workspace first; an installed extension rhythm stamps without a workspace copy, and the docs-shaped work rhythm stays as reference material at `plugins/docs-discipline/docs/work.md`.

### Changed

- The docs suite's census scans scripts and engines only, so a private data asset is not read as shell code.
- The docs-discipline package declares the module and its rhythms only; its grammar rides inside the module, and its installed rhythms are `docs-authoring` and `docs-drift`.

### Removed

- The shared `.contexture/extensions/templates` tree and the docs package's templates part; the docs corpus grammar moves into the docs module.
- The docs-discipline package's installed `work.md`; starter-rhythms owns the installed generic `work`, and the two packages no longer collide.

### Fixed

- `ctx session record --rhythm=<name> <N> <GATE>` resolves an installed extension-root rhythm, and a workspace copy shadows it; a missing rhythm names both roots.

## [0.60.0] - 2026-11-02

MINOR: the module system lands: the standard module folder and its manifest grammar, the extension root as the packages' overlay target and the core's second read root, the package installer and uninstaller with the extension-root-only overlay and its collision checks, the package manifest's feature and driver kinds, the catalog mirrored into the extension root, the authoring guide, and the module suite. The storage stays the core's; the session and the unit module follow.

### Added

- The standard module folder: the module file's grammar (the summary, the version, the description hash block last, the refused requires) with the private `ctx _module` reader and the discovery validation; the laws fragment, the data declaration, and the install and uninstall part hooks.
- The extension root `.contexture/extensions`: the packages' overlay target and the core's second read root, with the engine's workspace-first discovery and the collision warnings, the resolver's extension driver tier, the two-root store-data owner scan, the extension rhythm index, and the `CTX_ROOT`-absolute docs library and template.
- The package installer and uninstaller: the extension-root-only overlay, the `.state/<package>.files` record of paths, modes, checksums, and law fragments, the collision table (an outside or core path, an unrecorded or another package's file, a module name against a builtin, a workspace module, or a reserved name, a driver name against posix or ahead of the extension root, a duplicate namespace, a malformed manifest), the re-install as an update, the read-only refusal, the part hooks' order, and the uninstall's preservation.
- The package manifest's two kinds: the feature package and the storage-driver package, with the typed parts and their extension-relative paths, the driver name and the `storage.driver` mapping, the three version lines, and the refused requires; the private `ctx _package` reader enforces it.
- The five packages' manifests and the mirror: the docs module, its rhythms and template, the fts5 driver, the ast-doc-graph module, the toolchain filters, and the starter rhythms under `.contexture/extensions`.
- The authoring guide and the worked example at `tests/fixtures/worked-package`, with its own 33-assertion test.
- `tests/module-tests.sh` as the 16th gate job (241 assertions) and the fast loop's module selector.

### Changed

- The fts5 driver is a storage-driver package part, not a module: the engine never lists it, and `storage.driver: fts5` resolves from the extension root ahead of the transitional module tier.
- The session wrapper, the docs module, the runner, and the lanes reach the core through the extension root's contract; the docs module's corpus writes go through the library and the store.
- The overlay's docs laws move into the docs module's fragment; the lane-isolation clauses live in the lane module's laws.

### Removed

- The storage-fts5 module file (the driver is a package part); the lane-isolation package (its clauses are the lane module's laws); the old `.contexture/modules` homes of the docs module, the fts5 driver, the ast-doc-graph, the toolchain filters, the starter rhythms, and the lane (the live drawer adopts the extension root).

### Fixed

- The installer prunes the folders a stale-file removal empties, so a dropped module can be re-added.
- The package-manifest reader refuses a part path with an empty segment.
- The uninstaller preserves and reports any record path outside the extension root, under the state area, or carrying a dot segment.

Commits in the range: b7a07b6 (the standard folder), e597152 (the extension root), 518854c (the package overlay), 5e27a9e (the manifests), 9a49737 (the catalog), 784c288 (the guide), 1809058 (the module tests), 401d833 (the review and its three hardened findings), and the release commit.

## [0.59.0] - 2026-11-02

MINOR: the storage core lands as a core mechanism, not a module: the resolver, the store contract, the module-facing library, the optional search schema, the transactional batch and the scan, the split descriptor, the error shape, and the committed differential fuzzer, with the storage module retired and the driver at version 3.0.0. The record's 38 typed functions stay on the driver until the unit module moves them; the batch and the scan are additive.

### Added

- The storage core at `.contexture/storage`: the driver resolver, the store-data reader, the `store-search` engine, the module-facing library (`store_list`, `store_get`, `store_put`, `store_delete`, `store_changes`, `store_batch`, `store_scan`, `store_search`, `store_require`, `store_has`, `data_get`, `data_emit`), the store contract README, and the posix driver.
- The store family: the transactional batch (an ordered put/delete list in one namespace over the stdin payload, all or none, the first failure naming the 1-based action and key) and the scan (the namespace's items under the module pattern, bytewise, the raw value in base64, no limit) beside the five.
- The optional search schema in the data file in the flat and the document-set forms; the exact rule over the raw stored value on every driver; the ranked extraction where the driver declares `search.schema` (the fts5 store FTS index, the write-time derivation, the schema-signature rederive); the generic value fallback.
- The module storage declaration's minimum: the namespace and the key pattern required; the root, suffix, changes, format, and search keys optional with the posix defaults (the root = the namespace, the suffix empty, the changes false); the variable-depth final placeholder shared by the docs's `<repo>/<slug>` and the unit module's `<unit>/<path...>`.
- `tests/store-fuzz.sh`: the committed differential fuzzer (a seeded write sequence into posix and the fts5 plugin's own copy, every answer and read compared byte for byte, a coverage guard, and a `--plant` mode), a 15th gate job.
- The split descriptor's `store` array and the `search.schema` token.

### Changed

- The descriptor splits: `functions` is exactly the 38 record names, `store` is the seven data names in fixed order, and the driver version is 3.0.0 under contract 2; the handshake keeps a record-only driver valid and refuses a partial store family, a token without the family, an outside name, and a function outside the 38, and requires `exact` among the search modes.
- The error shape is one line across every storage surface (`<function>: error: <message> (<CODE>`) with the batch's action context, the scan's staged answer, the ref re-frame, the module codes at tier 1, and the resolver's exception; no new core code.
- The docs module reaches the corpus through the core library, not the resolver; the session wrapper stays as the compatibility path.
- The resolver's tiers gain `.contexture/storage/drivers`; `storage.driver` in `.contexture/config` is the contract, and the legacy `session.storage.driver` and `.contexture/storage.conf` reads stay transitional.

### Removed

- The storage feature module (`.contexture/modules/storage`): the storage is a core mechanism, not a module, and `ctx help` no longer lists it.
- The posix driver's old home under the session module's `drivers/`: it moves to the storage core.

### Fixed

- The scan stages its answer, so a mid-scan read failure prints nothing on stdout and the encoder's stderr is suppressed; the search re-frames the private engine's refusal as `store.search` with the same code; `store-b64` refuses a missing or unreadable file.
- The fts5 ranked search encodes a query holding a double quote correctly and stages its answer, capturing the sqlite stderr.
- The fts5 `store.delete` takes the namespace lock before the existence check, so two concurrent deletes answer one success and one not found.
- The handshake requires `exact` among the search modes and each of the 38 record functions once; the fts5 `store.get` refuses a schema-5 database; the fts5 `store.changes` and `store.twin` print one stderr line.

Commits in the range: ce9ea82 (the storage core's foundation), 5dac510 (the data declaration), 9371679 (the search schema), 6ea8523 (the batch and the scan), a0a08e9 (the descriptor split), ce9ec51 (the error shape), 9d0c16c (the differential fuzzer), ad3eabf (the independent review and its six hardened findings), and the release commit.

## [0.58.3] - 2026-10-29

PATCH: a SIGKILLed writer no longer poisons the workspace: a stale unit or store lock is recovered from its holder pid, and a killed verb's per-verb scratch is swept by the next dispatch.

### Fixed

- The posix and fts5 unit and store locks carry their holder's pid; a waiter removes a lock whose pid is gone and proceeds, while a live holder still refuses ERR_STORAGE_LOCKED.
- `ctx` names one per-verb scratch root and exports `CTX_SCRATCH_ROOT`; the verb library and both drivers stage under it and remove it on return, and the next dispatch sweeps a root left by a SIGKILLed verb.
- The session suite's P2 residue case tests each pattern on its own with a planted single leak, and the new KR section proves the stale-lock recovery, the live-holder refusal, and the scratch sweep on both drivers.

Commits in the range: cfb9a43 (the recovery) and the release commit.

## [0.58.2] - 2026-10-29

PATCH: the test suites regroup into a fast inner loop and the full pre-land gate, the slow jobs run concurrently, and every check stays.

### Added

- `tests/fast.sh`: the fast inner loop with nine area selectors (`unit`, `engine`, `record <group>`, `driver posix|fts5`, `docs`, `docs-fts5`, `plugin <name>`, `base`); it is POSIX sh and awk, adds no dependency, treats 77 as a skip, and never replaces the full gate. `tests/README.md` documents the three layers, the pre-commit and pre-push sets, and the layer map.
- `tests/base-only-tests.sh --skip-core`: the B1 to B5 payload checks alone (145 assertions), keeping the full run at 152.

### Changed

- The session suite's fold section runs as group 4, so the old three groups and FC run at once; the counts stay 1,151 posix and 1,062 fts5.
- The base-only suite launches its seven nested posix suites before B1 to B5 behind a capped rc-file poll, and the storage-fts5 suite runs its seven sub-suites the same way; the verdicts, counts, and fixed output order are unchanged.
- The operations corpus documents the four session groups and adds the fast inner loop step.

### Fixed

- `tests/fast.sh` refuses the `.` and `..` plugin names that resolved outside `plugins/`.

Commits in the range: f5aff16 (storage-fts5 sub-suites concurrent), 208a3d0 (session group 4), 19c139b (base-only nested concurrent), 87e85fd (the fast loop and layer docs), 11b8d51 (the plugin dot-name refusal), and the release commit.

## [0.58.1] - 2026-10-29

PATCH: the docs discipline closes its two latent read gaps, the gate matrix stays inside the workspace, and the agent corpus names the storage-fts5 driver.

### Fixed

- `ctx docs query` forms that match nothing now refuse rc 1 as the help states: a search term, a rule category, a pitfall severity, an edge channel, a section, and a file owner never answer a plausible-but-empty success.
- The docs audit reads the grammar schema's pitfall fields and refuses a class outside its enum or a missing required field, so a hand edit cannot escape the read check the write verbs already enforce.
- The docs gate matrix builds its fixtures under the workspace drawer's `.contexture/tmp` and the suite runs it with `TMPDIR` pointed at an empty watch folder, proving the watch stays empty.

### Changed

- The agent corpus's plugins doc names the storage-fts5 driver among the six bundles, with its record and store contract and its pitfall; the retired import wording is gone.

Commits in the range: the release commit.

## [0.58.0] - 2026-10-28

MINOR: the generic module store decouples module data from the record; the docs corpus lives on it, and fts5 serves it beside the record with a change log. Every break is named below.

### Added

- The base storage module and the generic module store contract: the five functions (`store.list`, `store.get`, `store.put`, `store.delete`, `store.changes`), the module data file (namespace, root, suffix, key pattern, changes), the exact-key rule with the ASCII case-twin refusal, the bytewise list, the atomic per-key put, the optional generic change log, the descriptor at 38 record plus 5 store functions, TC70, `tests/store-compliance.sh`, and the no-base-to-docs boundary. The session module's resolver becomes a compatibility wrapper over the storage module's resolver.
- The docs corpus on the generic store: the docs module's data file, the `ctx docs` write verbs writing through the store, the logical address `docs/<repo>/<slug>.md`, and the docs suite capture parity (72 byte-identical captures plus 4 named store-mode verdicts).
- The storage-fts5 store: the `store` and `store_changes` tables, the five store functions natively in SQL, the generic change log, and the schema 4 open path that adds the store tables to a store created before them without a version bump; the legacy docs tables stay untouched and unread.
- The storage-fts5 module README: the module-folder map of the schema, the SQL layout, the store, and the plugin's cases; the plugin README stays the adoption guide.

### Changed

- The docs module reads and writes through the store; the six corpus methods and their tokens retire; a driver without the store still serves the record. The descriptor is the final 38 record plus 5 store functions with the optional `store` and `store.changelog`.
- The posix driver maps a module's declared root under the workspace, so the docs corpus stays where it was and the logical addresses replace the display paths; fts5 holds the same bytes in its store with a change log per write.
- The guides are trimmed to catalog level and link the module READMEs: the docs module and storage-fts5 internals live in their module READMEs; README lists `modules/storage` in the payload and states the logical corpus address; the workspace overlay points the corpus map at the module README; the released guides describe the posix and fts5 drivers only.
- The base onboarding procedure adopts the base alone; the plugin catalog is the optional addition the adoption guide and the plugin READMEs describe.

### Removed

- The six corpus methods (`corpus.list`, `corpus.read`, `corpus.write`, `corpus.remove`, `corpus.mount`, `corpus.changes`) and the `corpus.store` and `corpus.changelog` tokens; a driver without the store still serves the record, and the old corpus tables are not read.
- The driver resolver's `sqlite-fts5` and `storage-fts5` aliases for the `fts5` driver (breaking): configure the driver by the name the plugin declares (`fts5`).

### Fixed

- The review fixes on 25caa9a: the posix store refuses a key its case-insensitive root cannot represent exactly beside a stored key (F1); the docs edit engine no longer stores a blank line after a splice point and the docs audit tracks a block scalar's body indent (F3 and F4, exposed under mawk); the fold test anchors its receipt check (F5).
- The base-only fixes: `ctx session index` answers rc 0 with an empty index when `.contexture/rhythms/` is absent, so a bare base-only install completes its boot step (BG1); an exact-search snippet strips a field value's double quotes only as a pair, so a lowercase field line (the state's `next_action`) keeps its closing quote (BG2).
- The base-only gate: `tests/base-only-tests.sh` stages `base/` alone and proves the shipped base with no plugin (the no-plugin help, the 43-function posix descriptor, the record, lane, and store smoke over a synthetic data module, the absent-rhythms index, the store refusals, the no-base-to-docs census with a plant, and the posix core suites); `tests/store-compliance.sh` gains `--data-file`, and `tests/run.sh` runs the gate.

Commits in the range: b3ffa5a (the base module store), 5d48a5e (the fts5 store), cbe0dc5 (the docs corpus port), 25caa9a (the review fixes), and the release commit.

## [0.57.0] - 2026-10-27

MINOR: the consolidation fold consolidates a unit's live record into ordinary entries whose REFs name the batch, with the record as the state, the grain planned at the record's mechanical seams, and the open threads carried (a fold compacts history, never obligations).

### Added

- `ctx session fold <unit> [--lane=<lane> [--merge] | --check | --finish]`: one stateless verb over the record. The first no-lane call computes the live scope, partitions it once in journal order into chunks at the mechanical seams, coalesces the mechanical series (consecutive task receipts, a release with its land, a `part N` or lane-prefix series, a shared backlog REF), splits an over-12 chunk only as the last resort (recorded as `cap_split`, at the last seam in its first 12 or at the last entry with a `(cap split: no seam)` note), records the fold start, and prints the plan with the carried open threads, the first lane's manual, and the first act. A fetch returns one unclosed chunk, its entries, the lane's remaining chunks (never another chunk's entries), and the next act; `--merge` adds only the immediately following chunk's entries, the one permitted merge partner; a fetch never advances. The lane writes one ordinary journal entry with `ctx session record`: the one-line synthesis in the WHAT, one REF per constituent plus any external report, and one folded closer per non-thread constituent; a carried open thread is REF'd as context, never closed; a merge records its same-topic reason in the WHAT as `(merged: <reason>)`. `--check` derives the batches from the live post-plan entries' CLOSES and REFs, treats a scoped live entry carrying THREAD other than none as carried (never `SCOPED_LIVE`), proves every batch REFs the carried threads in its chunks and the closed receipts are the scope minus the carried threads, no non-thread scoped entry remains live, and the audit is clean with its open-thread tail; it names every defect class, the grain's included (`CONSTITUENT_CAP`, `WHOLE_ANCHOR_BATCH`, `MERGE_BEYOND_NEXT`, `MERGE_REASON_MISSING`). `--finish` writes `FOLD FINISH v4 ... covered=<n> carried=<m> open threads ...` and closes the fold start done; the carried threads stay live and a live receipt refuses a second one.
- The grain is mechanical: the plan owns the batch boundaries, coalescing the series and splitting at the seams; the over-12 split is the plan's last resort, never a hard cap on a seam-sized batch; the fetch hands one chunk at a time; the lane merges only the immediately following chunk with a recorded reason; a whole-anchor batch is refused; a lane never splits a chunk.
- Open threads are carried, not folded: the fold leaves every open obligation live and visible, references it from its batch, and reports the carried count in the finish receipt; a batch that closes a carried thread (`THREAD_CLOSED`) or skips its REF (`CARRIED_UNREFERENCED`) refuses the check.
- The lane manual teaches the ordinary record command, the refs and closers as the batch (open threads REF'd and never closed), the one-chunk handoff and the `--merge` next-chunk handoff, the same-topic reason, the supersession repair, the boundary, the finish, and the no-digest rule; every step goes through the runner.
- Tests FC1 to FC17 cover the command surface and the manual, the plan and the partition (a zero-milestone anchor, a tail, a closed entry outside the scope), the lanes, the one-chunk fetch and the merge fetch, the lane's normal entry, the merge with its reason, the boundary, the coverage check and every defect class, the carried open-thread path (live, visible, counted, tail kept), the supersession repair, the finish and its idempotence, the long one-line WHAT, the NUL and CR refusals, the one-chunk handoff, the merge reason, the last-resort split, and the whole-anchor refusal.

### Changed

- `docs/the-engine.md` and `docs/the-record.md` document the consolidation fold, its mechanical grain, and the carried open threads; `README.md` carries the command row; `docs/modules.md` describes the fold's role; the journal template and the `@journal` folding law state the mechanical grain and that a fold compacts history, never obligations, and that open threads stay live and are carried.
- The live drawer adopts the base session module.

### Fixed

- The v3 digest path, the full bucket-set checkpoint and its percent encoding, and the `CHAPTER_FOLD` milestone leave the command, the tests, and the guides. The v3 draft was never released.

## [0.56.0] - 2026-10-25

MINOR: `ctx session active` carries each unit's recency and orders the field newest first.

### Added

- `session.list` answers the UnitListing schema: the UnitSummary fields (unit through extra_lines), then `last_event`, the date the last main-journal item carries (an anchor's stamp date or an entry slug's `YYYY-MM-DD` prefix), null when the last item carries no date or the journal is empty; lane journals are excluded. The posix derivation is a backward head-line scan of the manifested journal, the fts5 derivation a last-row lookup over `journal_items`; both answer the same JSON for the same record, with the stored schema, `session.units`, and the 38-function contract unchanged.
- `ctx session active` prints two spaces then `last_event: YYYY-MM-DD` after each unit's objective lines when the date is known, and orders the ACTIVE units newest first, with a bytewise unit tie-break and undated units last; the verb help names the field and the order.
- The compliance suite pins the derivation as TC80 (an A1-only unit answers null, a recorded entry its date, a stamped anchor its distinct stamp date) and asserts session.list's bytewise order; the session suite pins the active date line, the newest-first order, and nulls last; the counts are 74 cases on posix and 68 on every other backend.

### Changed

- `tests/parity-v054.sh` retires the active view: the intentional output addition and order change leave nothing to compare against the old base, so active leaves the kept-view list.

## [0.55.3] - 2026-10-25

PATCH: the runner's capture sink is anonymous; a command can no longer read its own captured output.

### Fixed

- `ctx run` creates its stdout and stderr capture files in the workspace scratch drawer and unlinks them before the wrapped command runs. The runner keeps open read and write handles, so the capture lives without a directory entry: a recursive command can no longer find, read, and re-emit its own output. This closes the self-referential loop that grew a capture file until the disk filled. Tests pin the capture's invisibility, stdin preservation, stderr separation, and exit-code preservation.

## [0.55.2] - 2026-10-24

PATCH: clean up physical file leakage in session ref renderer.

### Fixed

- The session ref renderer during session load with `ref_sessions` output `# --- ref knowledge.md ---`, leaking the physical storage file extension. Rendered delimiter is now `# --- ref knowledge ---`, consistent with `# --- ref live journal ---` and the docs-audience-separation law.

## [0.55.1] - 2026-10-22

PATCH: a wording change to the harvest law, no artifact shape changed.

### Changed

- The harvest lands by the agent's judgement: a candidate that meets the bar lands in knowledge and its entry closes by reference, and a candidate that does not drops; no approval gate. The unit close promotes durable knowledge by the same bar. The law, the refresh and close steps, and the guides follow.

## [0.55.0] - 2026-09-30

MINOR by the version ceiling; every break is named below.

### Added

- The storage contract, contract 2: every session and lane command maps to one storage function with fixed arguments, payload, answer, and refusals (38 record functions beside the 6 corpus methods kept as shipped); base sends the parameters and renders every text view from the data the function returns, so every backend prints the same text; each backend stores the record its own way and enforces the record rules itself, each rule pinned by a compliance case. The capability descriptor `{driver, version, contract, functions, search_modes, optional}` replaces the capability token lists. No command moves a record between backends: a record reaches another backend by re-entering it through the ordinary verbs, a corpus through the `ctx docs` write verbs.
- `ctx lane create <unit> <lane>`: the dispatcher lands the recipe on stdin, stored as given with an empty lane journal; an existing lane refuses rc 1 (`ERR_ENTITY_EXISTS`).
- `ctx session entry closure <unit> <slug>`, `ctx session units <repo>`, and `ctx session refs-to <unit>`: the three named looks of the former query family that no typed verb carried.
- `ctx session record --rhythm="<name> <N> <GATE>"` (checked against the rhythm file) and repeatable `--ref`, `--closes`, and `--supersedes`, one line each; `ctx session task update --refs`; repeatable `--ref` on `finding add`, `finding update` (replacing the list), and `ctx lane record`.
- `ctx session diagnose` prints the descriptor as lines (contract, functions declared, the search modes the driver declares, optional capabilities, storage health, ACTIVE units).
- New answer fields for content the schema fields cannot hold: `extra_fields` on State, Task, Entry, Finding; `head_text` on Task, Entry, Anchor, Finding; `extra_lines` on State, Task, Entry, Anchor, Finding; `legacy_status` on Entry; `extra_text` on Closer; an Opaque item answers `head` and `lines`; the Anchor answer carries `date`.
- Tests: the compliance suite states contract 2 in 73 cases on posix and 67 on every other backend, every case asserting the data returned; fixtures a backend can hold are built through the functions and every backend is held to the same read answers (TC76), while legacy text is planted as posix files in six posix-alone cases; the session suite reads through the verbs on every driver; `tests/lib/content.awk` compares text views by content; `tests/parity-v054.sh` compares every kept view of two bases over copies of real units; the governance suite's G5 census keeps unportable awk replacement escapes out; the storage-fts5 suite gains `test-schema`, `test-verbs`, `test-version`, `test-derive`.

### Changed

- Every session and lane verb is an sh script over one shared verb library, one JSON flattener, and one renderer. `--json` prints the storage function's answer unchanged, compact and in the contract key order, so every `--json` shape changes to the contract schema.
- Every item reads in one canonical layout on every driver (task, entry, finding show, resolve, board, load, lane show journal, active, units, exact search): a legacy item stored in another field order, spacing, or quoting prints in the canonical lines with every value kept, content the schema cannot hold in the named fields above. A posix file keeps every byte until a write touches one of its items; the touched item is then stored in its canonical lines. A block value drops its trailing whitespace-only lines on every write and read.
- `ctx session search` requires `--mode` (breaking): without it the verb refuses rc 1 naming the modes the configured driver declares; `exact` is the one mode every backend implements (a case-insensitive substring of one line, over the rendered text); a mode the driver does not declare refuses naming the declared ones; results carry `score` (0 for exact).
- A closer takes only `<slug> (<verdict>: <reason>)` (breaking): `ctx session record --closes` and `--supersedes` refuse a bare target, a missing or unknown verdict (done, superseded, dropped, folded), an empty reason, or a reason holding a parenthesis, rc 1 naming the form; every closer target must name an entry the journal holds. A legacy closer or SUPERSEDES reason reads to its last closing parenthesis.
- Every REF and REFS element a write carries takes `<target>#<symbol>` (a # with text on both sides) or a whole target path holding a / and ending in a name, a root-level file written `./<file>` (breaking): a lone `/`, a trailing `/`, `./`, a bare file name, blanks (a Unicode blank and an ASCII control byte count as one), and double quotes refuse rc 1 naming both shapes; stored values read as they are.
- `ctx session stamp <unit>` takes the unit alone and appends `@anchor A<N> <date>` (breaking): a text argument refuses rc 1; `session.stamp` takes `date` instead of attention; the load's last page hands off to stamping the new period; the laws' load receipt wording goes (anchors are period ordering); legacy anchors holding receipt text read as stored.
- Every payload field and document a verb carries (a lane recipe or report included) that is not valid UTF-8 or holds a NUL byte refuses rc 1 naming the field, before any driver call; legacy posix files holding such bytes keep reading.
- Task status moves are the backend's rule: `start` moves only a `TODO` task, `complete` a `TODO` or `IN_PROGRESS` task, `reopen` an `IN_PROGRESS` or `DONE` task, `drop` refuses an `IN_PROGRESS` task that `next_action` names (`ERR_INVALID_TRANSITION`); `ctx session next` and `task start` refuse a pointer that omits an `IN_PROGRESS` task (`ERR_POINTER_INCOMPLETE`); `task update` and `finding update` with no field refuse rc 1.
- Completion and drop receipts are written by the backend in the same write as the status change, their slugs taking a `-1` suffix while the journal holds the slug.
- Every verb refuses an unknown flag or an extra positional argument rc 1; every write refuses a `CLOSED` unit rc 1 (`ERR_UNIT_CLOSED`) at the backend; record-rule refusals print one fixed line, `<function>: error: <message> (<CODE>)`; entry.record and both receipts refuse a malformed or missing `current_anchor` rc 2 (`ERR_STORAGE_CORRUPT`).
- `ctx lane record` refuses a THREAD that is empty, `true`, or `false`, as `ctx session record` does.
- Under posix a `lanes/<lane>` folder holding no recipe, journal, or report is no lane: lane show and `lane.get` refuse it, every listing skips it, `ctx lane create` of its name lands beside its files.
- The capability handshake reads contract 2 at dispatch: a descriptor that does not declare it or lacks a record function halts rc 2 (`ERR_DRIVER_PROTOCOL`) naming the gap, and a driver's own refusal line passes through a failed handshake; `require` and `has` answer the optional capabilities and `search.mode.<m>`.
- The POSIX driver is rewritten to contract 2 in POSIX sh and awk (a canonical renderer, the legacy parse into named fields, the functions and the audit) and stages every write inside the sessions folder, renamed into place under the unit lock; a write touching several files rolls back on a failed step or an interrupt. Its JSON strings and every payload field escape by split and concatenation, so the record reads the same under every awk, Debian's busybox awk included.
- The FTS5 driver answers every function natively in SQL, with no posix delegation or unit materialization, and holds typed rows only; it needs sqlite3 3.44 or later (`storage.health` reports error below it). Its store is laid at schema 4 in a new or empty file, and a store at any other version refuses every function rc 2 (`ERR_STORAGE_SCHEMA`) naming its version, with no in-place upgrade and no backup: move it aside and re-enter the record into a fresh store. The storage-fts5 module carries no verb of its own.
- The laws: `@query` search requires a mode, `@record` references names the two pointer shapes, `@journal` anchors are period ordering, `@boot` step 8 stamps the new period. The engine guide states the exit tiers' interrupt rule: rc 0 means landed; after an interrupt any other exit means check with a read. The README command table, ONBOARDING, the guides, the session module README, and the templates follow the new interface; the agent corpus follows through the docs write verbs.

### Removed

- `ctx session append`, `amend`, `query` (all ten kinds), `flip`, and `drop`: each name prints its replacement rc 1 (`append`: record, task add, finding add; `amend`: task update; `query`: entry show, entry list, entry closure, finding show, resolve, search, units, refs-to, lane show; `flip`: task start, complete, reopen; `drop`: task drop).
- The raw block stdin inputs of `ctx session record`, `task add`, `task update`, `finding add`, `finding update`, and `ctx lane record`: the typed flags are the only write inputs, so no markdown crosses the command interface.
- `ctx storage-fts5 migrate` with its `index.sh` and `closer.awk`; no command moves a record between backends.
- The contract 1 driver methods (`artifact.read`, `artifact.write`, `artifact.list`, `session.init`, `entry.anchors`, `lane.status`, `lane.close`, `resolve.ref`) and its capability tokens; `session.pointer`, `task.show`, `entry.show`, `finding.show`, `lane.show`, and `lane.report` renamed to `session.next`, `task.get`, `entry.get`, `finding.get`, `lane.get`, and `lane.write_report`.
- Payload files an update copy does not delete, removed from an adopted drawer by hand: `session/scripts/append`, `amend`, `query`, `flip`, `drop`; the posix driver's `load_bios.awk`, `parse_blocks.awk`, `serialize_blocks.awk`; in an adopted storage-fts5 module `scripts/migrate`, `index.sh`, `closer.awk` (the plugin README's cleanup step).

### Fixed

- The typed task verbs allowed any status move, so a `DONE` task could restart silently; a same-day complete, reopen, complete wrote a colliding receipt slug; the posix driver's lane creation overwrote an existing lane's journal; the audit printed its record checks in the awk's hash order, which differs between awks.
- A legacy line carrying a carriage return put the CR into typed fields; fts5 read back a block value ending in whitespace-only lines differently from posix; `task update` and `finding update` with a raw block on stdin answered updated and changed nothing.
- The docs plugin's glob patterns escape a dot as `[.]`.

## [0.54.0] - 2026-09-27

### Added

- The docs corpus behind the storage driver: the SPI gains a corpus subsystem (`corpus.list`, `corpus.read`, `corpus.write`, `corpus.remove`, `corpus.mount`, `corpus.changes`) with the optional capabilities `corpus.store` and `corpus.changelog`, outside the mandatory handshake, so a record-only driver keeps serving every session verb. `driver-resolver` gains `require` and `has`, with a verdict cache per capability set. The POSIX driver serves the corpus as files under `docs/<repo>/<slug>.md`; the FTS5 driver keeps it in its store with a change log.
- Every `ctx docs` read verb (query, audit, check, gate, nudge) reaches the corpus only through the configured driver, by one helper; under a store the verbs print the same doc paths the files driver prints. `ctx docs nudge <unit> [<repo>...]` reads the active task through `ctx session`.
- Ten write verbs, each checked against the grammar and audited over its repo before anything is stored, then stamped with its operation and the workspace git HEAD: `ctx docs new`, `write`, `header`, `rule`, `pitfall`, `entry`, `section`, `replace`, `remove`, `ids`. `ctx docs query <repo> <slug> --entry <block>/<key>` prints one entry's raw lines.
- `ctx docs changes [--since=<rev>]`: the corpus half of a delta under a change-log driver, one net status line per doc written since the current HEAD.
- Ids for contract rules (`<slug>-r<N>`) and responsibilities (`<slug>-o<N>`) on the entry's second line; `ctx docs ids [<repo>] [--dry-run]` keys a legacy corpus once.
- The grammar template carries a machine-readable schema section (`#%` lines) with an agreement check against the prose and the audit's lists.
- `ctx storage-fts5 migrate --corpus` (with `--prune` on export) moves the corpus both ways through the POSIX reference, byte-identical round trip; the FTS5 schema reaches version 3 (tables `docs` and `doc_changes`), and an older database climbs to it on its next open.
- The docs-discipline suite runs twice in the gate (`plugin:docs-discipline` and `plugin:docs-discipline:fts5`), staged from the shipped copies, with the single-door census, the write-verb table, the delta-source cases, the migration round trip, and the capture parity against the files driver. The compliance harness grows to 51 cases in 13 suites (the corpus store and the resolver's optional capabilities).

### Changed

- Under a change-log driver the check drops the blanket rule and the untracked-claimant verdict (a doc refreshes only the code its own sources name), and the gate composes the code half from git with the corpus half from the store; `--drift` under a store prints a deferral notice. The files driver keeps git as before.
- A bare `ctx docs audit` audits the whole corpus instead of refusing; an absent doc, an unknown repo, and an empty corpus refuse rc 1 with a named message (an awk open error rc 2 before); under the files driver an explicit path to a file outside the corpus folder refuses rc 1 and names `ctx docs write --dry-run` for drafts; the backlog-file nudge refuses a path inside the sessions drawer; the usage lines of a bare `ctx docs check` and `ctx docs nudge` name the repo and unit forms.
- The bare `ctx storage-fts5 migrate` moves the corpus beside every unit; an empty source never empties the destination.
- `corpus.changes` rows carry six fields, the doc's prior state (`absent` or `present`) included, so the net status tells an added doc from a modified one.
- `corpus.write` refuses, on every driver, a key that folds onto another doc's or repo's key under ASCII case (`ERR_ENTITY_EXISTS`); every corpus method acts on the exact key alone, a case twin reading as absent.
- The audit keeps one id namespace per repo across every id field (message `duplicate id`); `ctx docs query --pitfalls` lists only `@pitfalls` entries; a backslash in a query option is literal, since free text reaches the engines through the environment, never `awk -v`.
- Removing the last item of a list field removes the field, refused where the field is required; a `ctx docs write --replace` carrying the stored bytes writes nothing and logs no change.
- The laws docs-are-code, corpus-untracked, corpus-reconcile, docs-audience-separation, and harness-free, the @layout docs line, and the docs-drift, docs-authoring, and work rhythms read the store-aware way; the guides follow. The ast-doc-graph plugin still reads the corpus as files and indexes no docs under a store driver, documented as a limit.

### Fixed

- `ctx docs query --pitfalls` credits a pitfall that ends a doc to its own doc, never the next doc's slug.
- `ctx docs replace` refuses a carriage return; a `--stdin` value of any size reaches the write verbs through a payload file instead of the environment.
- On a case-insensitive filesystem the POSIX `corpus.read`, `corpus.remove`, and the repo-filtered `corpus.list` and `corpus.mount` answered for a key that differed from a stored doc's only by case, and a twin remove deleted the stored doc.

## [0.53.2] - 2026-09-27

### Changed

- The ship gate (`tests/run.sh`) runs every suite concurrently: each suite runs as its own job with its own output and exit code file (never read through a pipeline), the output and outcome lines print in the previous fixed order, `GATE_SUITE_TIMEOUT` (default 1200 s) stops a stuck suite with its whole process tree and fails it, `GATE_JOBS` caps how many suites run at once, and every suite reads stdin from `/dev/null`. The same suites, assertion lines, and counts as before; the gate runs about 3.5 times faster.
- The session suite runs its sections in three concurrent groups, each in its own sandbox, with the same assertions and the same summary line; `--group=all` runs the previous single-sandbox suite.

### Fixed

- Two test scratch names collided when two suites or two gates ran at once: the docs-discipline suite's staging folder and the ast-doc-graph DDL test's database (a `mktemp` template whose X run was not trailing); both now create a unique folder per run and remove it on exit.

## [0.53.1] - 2026-09-26

### Added

- `entry.record` takes an optional `ref` payload key: the REF line lands after THREAD and the success echo carries `ref` after `thread` (empty when absent), on both drivers.

### Changed

- One embedded double quote rule for every one-line quoted field: WHAT, a task OBJECTIVE, `next_action`, and the state objective accept an embedded double quote on every write path (append of an `@task` block, amend, `ctx session next`, and bootstrap, which accepts a single quote too); the newline and carriage return refusals stay, and every reader returns the value verbatim.
- Verb messages name the artifact and the unit, never a storage path, whatever the driver (for example `ERROR: missing state: unit <u>`, `WARNING: missing backlog: unit <u>`).
- `ctx session search --mode=exact` means one thing on every driver: a line matches when it carries the query as a substring, ASCII letters compared without case in the C locale, a column 0 comment never matching; the answer is one row per matching entity and section in record order, the first matching line as its snippet, `total_matches` counting those rows. The FTS5 driver answers exact queries through the reference search over its verbatim text; hybrid and trigram stay native.
- The `ctx session finding update` usage shows `--summary` and `--ref` as optional, in the help table and both guides.

### Fixed

- Backslash escaping is portable across awk implementations: every encoder doubles a backslash by concatenation instead of a `gsub` replacement, which busybox awk and `gawk --posix` read as a single backslash (a literal backslash n decoded as a newline, a trailing backslash escaped the next byte, JSON views broke); a dynamic regex string carries a real tab instead of an escaped one. The core suites run green under BWK awk, mawk, gawk, and busybox awk on both drivers; the absolute `/usr/bin/awk` shebangs stay, since an `env` shebang fails on Linux.
- The session suite's read-only store fixture restores the database's WAL and shared memory files as well as the database; on Linux a read-only WAL refused every later write.

## [0.53.0] - 2026-09-26

### Added

- Single store routing: every `ctx session` and `ctx lane` verb now reaches the record only through the configured storage driver (record, append, amend, flip, drop, next, stamp, refs, close, reopen, bootstrap, active, board, load, audit, refresh, every query kind, and finding update, supersede, drop), so a configured backend is the one store. New driver methods on both drivers: `artifact.read`, `artifact.write`, `artifact.list`, `session.create`, `storage.health`; the POSIX driver gains `finding.update`, `finding.supersede`, `finding.drop`.
- The FTS5 driver keeps every artifact's text verbatim and answers the record methods through the POSIX reference serialization over its stored text, so both drivers answer alike by construction and an export writes back byte-identical files; it stays native for the store, its index, search, health, and listing.
- `ctx session reopen`: marks a CLOSED unit ACTIVE again, the reverse of close.
- The capability handshake runs at dispatch for every driver but the bundled POSIX one, with a cached verdict per driver change; a driver missing a mandatory capability halts with rc2 naming it.
- The ship gate runs the full session suite twice, once per driver, and the SPI compliance harness against the shipped POSIX driver (`tests/storage-compliance.sh --driver-exec`); plugin suites exercise the plugin's own copy.
- Multi-target closers and legacy repeated slugs: one closer line may name several targets, an entry may carry several closer lines, and a closer closes every occurrence of a slug that stands before it; a legacy repeated slug stays readable (the audit warns with `LEGACY DUPLICATE SLUG`, rc unchanged) while a new repeat is refused.
- `entry show --json` carries the entry's `ref`; `ctx session record --closes` keeps a caller verdict verbatim.

### Changed

- The driver payload transport: free text reaches a driver on stdin (escaped key=value lines, a single document raw), never as an argv argument, so a lane report of any size lands. A driver written against 0.52.0 needs updating for this transport and the new methods.
- One search contract: both drivers return `entity_type`, `entity_id`, `section`, `snippet` per result (a ranked driver adds `rrf_score` and `sources`), and `--limit`, `--entity`, `--mode`, `--json` are honored; an empty query is refused. `entry list --group` and `--anchor` filter on both drivers.
- The task status vocabulary (`todo`, `progress`, `done`, `all`) maps to the canonical statuses in one place; an unknown word is refused.
- Every typed write refuses a CLOSED unit; embedded newlines and carriage returns in one-line fields are refused before any write; `ctx session append` accepts a WHAT carrying embedded double quotes.
- `ctx lane show <unit> <lane> report` is the documented scripted read path of a lane report (`ctx lane report` with no body reads stdin).
- Verb messages name units and artifacts instead of storage paths where the load warnings are concerned; `ctx session diagnose` reports the driver's own health and counts ACTIVE units exactly.

### Fixed

- Free text reached awk through `-v`, so a two-line `task update --desc` erased the whole backlog while reporting success, two-line `task add` and `finding add` landed nothing, and backslash sequences were rewritten; values now travel in the environment and a failed render exits 2 with nothing written.
- The POSIX driver ignored failed file commits (success printed on a read-only store); every failed write now exits 2, removes its temp, and releases its lock. Signal cleanup no longer depends on the shell's EXIT trap.
- `ctx lane report` and `ctx lane show` text views print the stored artifact byte for byte (the escape decoding and a quote-comma truncation were wrong).
- Task and finding defects found by the dual-driver test: `task update` dropping `--desc`, `--criteria`, `--details`; repeated finding names and lane entry slugs accepted or failing rc2 (now rc1 `ERR_ENTITY_EXISTS`); typed resolve refs unsupported or not found; a lane report resolve crash; `task add --refs` missing from the JSON; a malformed task slug accepted; an objective cut at an escaped quote; `finding supersede` of a missing predecessor exiting 0; a raw `@finding` block on stdin crashing; `record --slug` accepting an existing slug; `finding update --ref` ignored.
- The FTS5 migration: re-runnable import, supersession status derived from the record's references, every closer target imported with its verdict, an in-place schema upgrade of older databases, and derived index rows without trailing newlines.
- Help flags: `--help` and `-h` on every finding, task, and entry subcommand and after the record verbs print the usage instead of failing.
- The governance probe declares the lane module, and the ship steps stage the payload before the gate.

## [0.52.0] - 2026-09-26

### Added

- Storage Provider Interface (SPI): a normalized driver contract across session, task, entry, finding, resolve, lane, and search subsystems, with a standardized three tier exit code hierarchy (0 success, 1 semantic error, 2 driver error) and deterministic module owned driver discovery at `.contexture/modules/<module>/drivers/<driver name>`.
- The zero dependency POSIX filesystem driver as the default baseline backend, implementing the full SPI in pure POSIX `sh` and `awk` with atomic single file replacement and multi file transaction locking.
- The SQLite FTS5 storage driver plugin as the dogfood backend (`plugins/storage-fts5/`): a normalized relational schema, dual FTS5 virtual tables (Porter stemming for prose, trigram tokenization for code identifiers and multilingual text with Turkish diacritics preserved), pure SQL Reciprocal Rank Fusion search returning contextual snippets, full finding CRUD, and a bidirectional migration engine between POSIX markdown and SQLite.
- The agent semantic command interface: typed CLI flags across `ctx session` (task add, update, start, complete, reopen, drop, list, show; journal record; finding add, show, update, supersede, drop, list) and a dedicated top level `ctx lane` module (record, report, show), replacing raw block piping as the primary interaction surface while preserving it for bulk import.
- Universal search (`ctx session search`) and reference resolution (`ctx session resolve`) as record surfaces, returning ranked contextual snippets and formatted entity blocks without mode enums.
- `--diagnose` inspection on `ctx run` and `ctx session`, exposing runner and storage runtime state (workspace root, config, resolved driver, capability handshake, storage health, active units) without manual file inspection.

### Changed

- `base/AGENTS.md` governance consolidated: the `engine-blackbox` and `record-blackbox` laws replaced by a single affirmative `cli-doorway` law naming `.contexture/ctx` as the sole doorway to the runtime and the record; `@layout` pruned of internal implementation paths (`.contexture/modules/`, `.contexture/sessions/`, `.contexture/templates/`, `ONBOARDING.md`) and physical disk assumptions purged across `@record`, `@query`, `@subagents`, and `@close`.
- `@record` reframed storage agnostic: `the state`, `the backlog`, `the journal`, and `knowledge` are defined as abstract entities addressed through CLI verbs rather than physical files.
- `docs/the-engine.md`, `docs/the-record.md`, and `docs/plugins.md` updated for the storage abstraction, the SPI, and the FTS5 dogfood plugin.

### Fixed

- Uninitialized receipt variable in the FTS5 driver; missing `ctx session resolve` CLI verb coverage; missing `sqlite-fts5`/`storage-fts5` driver alias resolution; missing `.contexture/config` lookup in the FTS5 driver.

## [0.51.5] - 2026-09-25

### Added

- Added `record-blackbox` law to `base/AGENTS.md` and `docs/the-record.md`, establishing the record as a conceptual data surface accessed exclusively through `ctx session` tooling rather than raw file viewing or editor tools.

### Changed

- Grounded reference syntax across `base/AGENTS.md`, base templates (`backlog.md`, `journal.md`, `knowledge.md`), and `docs/the-record.md`: standardized on logical `target#symbol` references (such as `journal#slug`, `knowledge#NAME`, `file#symbol`) rather than physical relative filesystem paths (`path#symbol (journal.md#slug)`).
- Replaced file-centric phrasing in base governance with conceptual record terminology (`the record` as the single source of truth, `the state`, `the backlog`, `knowledge`).
- Updated `AGENTS.workspace.md` to explicitly teach CLI tooling access for the `ideas` module (`ctx ideas list, show, add, pick, drop`), decoupling workspace idea access from raw file operations.

## [0.51.4] - 2026-09-25

### Added

- Added `engine-blackbox` law and mechanical `TEST` to `base/AGENTS.md` and `docs/the-engine.md`, mandating that agents treat `.contexture/` runtime scripts as closed executables, discover contracts strictly through `ctx help` and templates, and rely on CLI error feedback rather than inspecting runtime script implementations.

### Fixed

- Complete CLI help coverage for `session` module: updated all sixteen verbs in `base/.contexture/modules/session/scripts/` to provide exhaustive usage lines, behavior explanations, exit codes, and self-contained copy-pasteable examples. Explicitly documented stdin block requirements for `flip`, `append`, `amend`, and `drop`, and clarified that `ANCHOR` is derived from state and must not be passed.
- Complete CLI help coverage for `ideas` module: updated `add`, `drop`, `list`, `pick`, and `show` in `.contexture/modules/ideas/scripts/` with usage, exit codes, examples, and the full `@idea` block schema for `ctx ideas add`.

## [0.51.3] - 2026-09-23

### Fixed

- Base layout module discovery: removed the workspace-specific `ideas` module leak from `base/AGENTS.md` and `docs/the-engine.md`, describing `.contexture/modules/` generically as discovered dynamically via `ctx help`.
- Dynamic module discovery at boot: updated `@boot` step 1 in `base/AGENTS.md` to invoke `.contexture/ctx help --all`, establishing runtime self-discovery as the single source of truth across all workspaces.

## [0.51.2] - 2026-09-23

### Fixed

- The docs check covers the guide pages: a depth-1 `docs/*.md` claimed by a corpus doc is governed, so a guide edit demands its claimant ride the same change; unclaimed markdown stays outside.
- The untracked-claimant verdict: a governed file whose claimants are all untracked reports `CLEAN (PROCESS-OWNED)` and hands the reconciliation to the process instead of a false `STALE`; one tracked claimant among several restores the delta rule.
- The close gate's self-planted matrix plants a local repository for the claimant trackedness probe (and fails loudly without git).
- Guide corrections: the `ctx help` row names the module summaries, the delegating-verbs count is precise (the exec wrappers, the parsed-options query, the self-contained gate), and the overlay sample shows the live local-amendment block.

### Changed

- This repository's agent-facing corpus (`docs/workspace/`) is untracked working state: gitignored, maintained through the overlay laws and the docs rhythms; the guides stay tracked and keep the docs-sync law.

## [0.51.1] - 2026-09-23

### Fixed

- The docs-discipline rhythms teach the module verbs: the work, authoring, and drift rhythms name `ctx docs audit`, `ctx docs check`, `ctx docs query`, and `ctx docs gate` instead of the retired instrument short names.

## [0.51.0] - 2026-09-23

### Added

- The plugin frame: `plugins/` replaces `examples/` as the tracked catalog of distributable overlays. A plugin mirrors the target tree (only `README.md` and `tests/` are plugin-meta), installs into an existing setup after adoption, and declares its own needs; five plugins ship (`starter-rhythms`, `toolchain-filters`, `lane-isolation`, `docs-discipline`, `ast-doc-graph`), each addressed as "the <name> plugin" and carrying adoption, needs, and contribution sections. `docs/plugins.md` carries the packaging, adoption, naming, and test-convention contract.
- Plugin suites: `plugins/<name>/tests/run.sh` runs a plugin's own suite; the upstream runner invokes every plugin suite by convention and reports it, and a declared need skips with the need named.
- The `docs` module from the docs-discipline plugin: `ctx docs query|audit|check|gate|nudge` over a typed-block corpus, with the engines private and the module README carrying the low-level map.
- The `ast-doc-graph` module: `ctx ast-doc-graph index|query` over the private pipeline (extractors, loader, schema, spec).
- The base tree: the shippable core is tracked under `base/` (a mirror of the target: `base/AGENTS.md` plus `base/.contexture/{ctx,modules/session,modules/run,templates,ONBOARDING.md}`). Its tracked tree is the payload: the archive and the update derive from it structurally, with no path tables to drift.
- The upstream test pipeline: `tests/run.sh` runs six core suites (filters, ctx, session, hooks, record-audit, governance) staged from the shipped engine, plus every plugin suite by convention; presence checks fail when a shipped surface carries no case; the ship gate states the run green before any commit, tag, or push.
- The docs-discipline corpus for this repository: `docs/workspace/` (conventions, the map, unit docs) audited clean, with the close gate wired into the close path.

### Changed

- The live root (`AGENTS.md` and `.contexture/`) is untracked working state in this repository: gitignored wholesale and never shipped. The development loop is: edit `base/`, ship, then apply `base/` onto the live drawer class-aware (sessions, rhythms, tmp, and local modules are never touched).
- The adoption and update commands read `base/`: `git archive <tag> base/ plugins/` then copy the base content into the target; the update strips the base prefix.
- The payload classes read: payload = `base/`, catalog = `plugins/` (shipped, no longer deleted at adoption close), workspace-owned = the live root paths.
- The plugin READMEs teach only `ctx` forms; the two bundles' instruments are module verbs now.

### Removed

- The `examples/` tree, superseded by `plugins/`; the plugin-side `.contexture/scripts/` interim paths; the pre-`base/` payload paths as the shipping source.

### Fixed

- The session suite's paging fixture computes the entry date at runtime; the record requires an entry slug's date prefix to be the current day, so the suite no longer breaks at a date roll.

## [0.50.0] - 2026-09-22

### Added

- The `ctx` engine: one public entry over the built-in session verbs, modules, and the `run` builtin; assembled help (`ctx help`, `ctx help --all`, `ctx <module> help [<verb>]`); engine-side verb validation with a uniform unknown-verb refusal.
- The self-describing module system under `.contexture/modules/`: a module file carrying the summary; verb scripts whose headers declare their summary, usage, and help lines; hook files that declare their point and mode; filter files that declare their match. The engine assembles; modules declare.
- Implicit hooks at six points (stamp, task-landing, close, load-pre, load-post, refresh): warn-continue by default, a block mode that stops the point, and a hidden runner the help surfaces never show.
- The `refresh` verb: the live board, the audit (its exit code is the verb's), then the refresh hooks.
- The `ideas` module: list, show, add, pick, drop over the upstream idea dump, as the first workspace module.
- `docs/modules.md`: the module authoring contract, from anatomy and declaration vocabulary to the walkthrough and the validation checklist.
- The workspace scratch drawer: `.contexture/tmp/` is the sanctioned, gitignored scratch root; engines and the test harness prefer it over the system temp.
- Unique same-directory temp saves in the record writers: concurrent write acts no longer clobber a shared temp name.

### Changed

- The record engine moves under `.contexture/modules/session/` as the base-shipped module; every surface teaches `ctx` forms; the legacy entry paths and their compatibility shims are gone.
- Stream filters live with the builtin `run` module; module filters merge after the builtin filters (name-sorted, first match wins, shadow warning, a priority-over directive for deliberate replacement).
- The update payload carries the engine, the builtin modules, the templates, and the run filters; workspace-added modules, rhythms, sessions, and tmp are never touched.
- The record's reserved-name set and the shim-free migration path are stated once in the module contract; the shell entry refuses nothing it cannot validate.

### Removed

- `.contexture/scripts/`, the legacy `session.sh` and `compact.sh` shims, and the top-level filters drawer: the engine and the modules are the whole surface.

## [0.49.1] - 2026-09-22

### Changed

- The filter test material leaves the shipped payload: the core fixture pairs and the harness move to the repository's `tests/` folder, navigated from the root README, and the setup's pairs to `examples/setups/tool-filters/tests/`. Adopting workspaces carry no test material; the upstream tests pin the shipped filters and the byte-identical adopted copies.

## [0.49.0] - 2026-09-22

### Added

- Command-identity filter selection in runner mode: `compact.sh` tests the wrapped command line against anchored `# command:` directives before the signature scan, so streams whose first signature sits past the 40-line sample window still select (a long-message `git show` selects the diff filter); a shadow warning names filters claiming one command.
- ANSI escape stripping pre-pass: escape sequences are removed before the signature scan and before the selected filter runs, while raw bytes stay for the fail-safe comparison and the passthrough.
- Recovery and safety guards: a shrinking filter whose output carries no recognized notice falls back to raw; notice-only output passes through; a false-green guard surfaces a non-zero exit with zero parsed diagnostics; per-filter `# stream: merged` keeps stderr in the filtered stream for compiler-style tools, while default stderr is whole on failure or empty stdout and tail-capped with its own notice otherwise.
- Selection transparency: `COMPACT_DISABLE=1` bypasses compaction with the exit code intact, `COMPACT_DEBUG=1` reports the selected filter and the matched line on stderr.
- Static fixture harness: `.contexture/scripts/filter-tests.sh` runs input and expected-output pairs through the filters, byte-compares, checks that every filter carries a fixture, and pins the runner mechanics (ANSI strip, command identity, notice-only false-green, recovery fallback).

### Changed

- Directive patterns reach awk through the environment, so backslash escapes in a `# match:` signature survive verbatim; directive values are whitespace-trimmed.
- The pytest filter collapses verbose summary counters, quiet progress runs, and surfaces XPASS and XFAIL.
- The vitest and jest filter matches the real reporter markers (pass, fail file, fail case, skip, and the colonless summary forms) with a failure-detail state; the byte-level multibyte bracket branches are replaced by literal alternation.
- The compiler filter matches the tsc terse, pretty, and standalone shapes alongside gcc, clang, and rustc, and adds the false-green guard; the diff filter collapses only after a hunk header, so blob shows and stat output pass verbatim, and its collapse marker names the recovery.
- The tool-filters setup reads as a menu: investigate the workspace's command streams before adopting, and carry the fixture pairs with the adopted filter.

### Fixed

- The wrapped command's exit status survives commands whose output lacks a trailing newline (direct status capture replaces the marker-based ingest).
- The raw fallbacks print no spurious newline for stderr-only commands.

## [0.48.1] - 2026-09-21

### Fixed

- The docs-discipline pack's drift gate closes three blind spots: the exclusion pattern's bare `spec` was unanchored and also swallowed `aspect`, `special`, and `specific` (now `[.]spec[.]`, `/spec/`, and `^spec/`); an architecture, overview, or workspace doc riding a change silently marked every file in the repo fresh (now reported as `FRESH (BLANKET)` plus an `ARCH-COVERED` count of the files no riding claimant covered); and the one-sided pipeline could never pass, because freshness registers only when a doc path appears in the same stdin stream. `@rule docs/drift` and the drift rhythm now require the two-sided delta, and the pack README carries the working command.

## [0.48.0] - 2026-09-21

### Added

- Incremental delta indexing for AST and documentation graphs: `examples/setups/ast-doc-graph/loader/index-graph.ts` supports `--delta` mode, opening existing databases without recreation; performs atomic cascaded deletions of old symbols, edges, and documentation records; re-links semantic `GOVERNS`, `WARNS`, and `COVERS` edges across standing database entities; updates file metadata in new `indexed_files` tracking table.
- Zero-daemon Just-In-Time (JIT) micro-sync: `bin/graph-query` checks filesystem freshness before query dispatch using system `find -newer` against `graph.db`; 0 dirty files executes directly with 0ms overhead; 1 to 2 dirty files triggers inline micro-sync via `ast-doc-index --delta` in ~300ms; 3 or more dirty files emits a non-blocking advisory notice to stderr while immediately executing the query; `--no-sync` flag bypasses freshness checks.
- SQLite Write-Ahead Logging and concurrency hardening: `schema.sql` and `graph-query` enforce `PRAGMA journal_mode = WAL` and `PRAGMA busy_timeout = 5000`, eliminating `SQLITE_BUSY` locking collisions between concurrent readers and micro-sync writers; explicit triggers (`trg_symbols_del_edges`, `trg_docs_del_edges`, `trg_rules_del_edges`, `trg_pitfalls_del_edges`) prevent orphan rows in polymorphic `edges` table.
- Multi-directory repository root discovery: `bin/ast-doc-index` automatically scans repository roots across all code directories (`components/`, `pages/`, `backend/`, `services/`, `hooks/`, `stores/`) when `--src-dir` is omitted, adhering to standard directory exclusions (`node_modules`, `dist`, `build`, `archive`, `.git`, `.contexture`, `.work`, `tests`, `__tests__`, `.worktrees`).

## [0.47.0] - 2026-09-21

### Added

- Directory listing compaction filter: `.contexture/filters/list.awk` provides zero-dependency discoverable compaction for POSIX `ls -l` and `ls -la` outputs; matches `total [0-9]+` and standard file permission signatures; strips redundant column overhead (permissions, owner, group, link counts) and condenses entries to clean `[dir]`, `[file]`, `[link]`, and `[dev]` indicators; collapses large directory listings (>40 items) into an elided summary preserving total file and directory counts; passes fail-safe checks with zero distortion on small listings.
- Universal command compaction standard: `@laws#compact-streams` elevates stream compaction to an unconditional invariant for all shell command executions; establishes direct call runner mode prefix (`.contexture/scripts/compact.sh <cmd>`) as the canonical pattern to preserve command exit codes and merge stderr automatically; `@interact` act step mandates the runner prefix for every command execution; `.contexture/templates/recipe.md` promotes `COMMAND_POLICY` to a mandatory instruction under `GROUND_AND_REFS`; `AGENTS.workspace.md` codifies raw command execution without `compact.sh` as drift.


## [0.46.0] - 2026-09-21

### Added

- AST and documentation graph setup: `examples/setups/ast-doc-graph/` links code symbols and call graph hierarchies to centralized documentation rules and pitfalls; intermediate JSONL data contracts (`symbols`, `edges`, `docs`, `doc_rules`, `doc_pitfalls`) decouple AST extraction from storage; SQLite relational schema with dual FTS5 virtual tables (`fts_symbols` with trigram tokenizer, `fts_docs` with unicode61 BM25 ranking) and cycle-safe recursive CTE queries; zero-dependency retrieval CLI `graph-query` wrapping system `/usr/bin/sqlite3` for sub-millisecond execution; unified single-shot repository indexing driver `bin/ast-doc-index`; automated pilot verification test runner `verify-pilot.sh`.


## [0.45.1] - 2026-09-21

### Added

- Stream compaction law and subagent piping rule: `@laws#compact-streams` mandates piping verbose command outputs (Git diffs, test runners, build cascades, repetitive logs) through `.contexture/scripts/compact.sh` to prevent context flooding; `@subagents` and `.contexture/templates/recipe.md` reinforce the piping rule across subagent dispatches; `README.md` introduces Stream compaction under Core concepts.


## [0.45.0] - 2026-09-21

### Added

- Discoverable stream filter architecture: `.contexture/filters/` establishes a modular drawer for stream reduction filters; each filter self-declares its match signature (`# match: <regex>`) or default status (`# default`); `.contexture/scripts/compact.sh` samples incoming streams and automatically selects the matching filter with zero CLI flags; core ships with `.contexture/filters/diff.awk` (unified diff reduction) and `.contexture/filters/log.awk` (generic log deduplication).
- Unified tool filters setup: `examples/setups/tool-filters/` provides adoptable ecosystem filters (`cargo-test.awk`, `pytest.awk`, `vitest.awk`, `go-test.awk`, `compiler-errors.awk`) that workspaces can copy into `.contexture/filters/` for automatic test runner and compiler compaction without adding maintenance overhead to core.


## [0.44.0] - 2026-09-21

### Added

- The stream compaction filter: `.contexture/scripts/compact.sh` and `.contexture/scripts/compact-filter.awk` provide zero-dependency token reduction for unified diffs and repetitive logs; piping into `compact.sh` collapses runs of unchanged context lines in Git unified diffs and deduplicates consecutive log entries with timestamp normalization; built-in fail-safe protection streams raw output unaltered if input is incompressible or if compaction produces empty or expanded output; command wrapper mode preserves the wrapped process's exit status.


## [0.43.0] - 2026-09-17

### Added

- The help forms: `help`, `--help`, and `-h` print the same text on the session entry point and on every docs-discipline instrument; the session table gains its orientation line; the bundle's `docs-audit`, `docs-check`, and `docs-nudge` wrappers join (the `docs-query` precedent), each answering the forms with what it does, its exact invocation, its exit codes, and an example, and delegating every other invocation byte-faithfully to its engine; `docs-gate`'s help lists the whole instrument family; every engine's usage head names its wrapper.

### Changed

- The dispatch vocabulary: one prose mapping (a subagent, the record's older name noted once at the folder's line) and `subagent` in every other surface, so the common term is what agents keep reading; `@subagents` opens with the dispatch definition (a step that names a subagent runs as a dispatched subagent: its own context, its own folder, its own report); the boot names the exact help command with its accepted forms; the kept paths and names (`lanes/`, the page filename, the setup name, the query kind) resolve unchanged.

## [0.42.0] - 2026-09-17

### Added

- The docs-discipline bundle's architecture shape gains the system map: an `@components` block for workspace-level maps beside the per-repository shape, registered in the audit; the template comments carry the interrogation method (datastore geometry, wire reality, domain equations, failure physics).
- The authoring rhythm runs eleven steps (adding the backlog declaration, the interrogation pass, the reconcile depth gate, and the cross-repository trace with signposts and bilateral links); the drift rhythm gains its backlog declaration.
- The gate warns on branch and commit lag by default and gains `--drift`, which evaluates the incoming remote delta (merge-base form) so locally ahead commits never read as incoming deletions; the scans cover nested, flat, and root-repository topologies.
- The check and query engines normalize quoted source globs and dual topology prefixes.

### Changed

- The authoring rhythm conforms to the one-line step form with the method one-homed in the template comments; the bundle's flavor is neutralized; the sample map teaches the system-map shape; the README documents the drift modes, the warnings, and the team semantics: only the un-reflected incoming changes are marked, a riding doc being the workflow's mark, the co-change test the mechanical net.

## [0.41.0] - 2026-09-17

### Added

- The `THREAD` field is required on every session entry: `THREAD: <what it awaits>` names the act outside the unit's own flow that must resolve the entry (the human's response, a dispatched lane's report, another unit's act), and `THREAD: none` marks a receipt. The recording doorway refuses a missing line, an empty value, a duplicate line, and the boolean spellings.
- The audit flags a missing `THREAD` from 2026-09-18 forward and prints the open threads with their targets; the board and the load tail render the open threads beside the open tasks; the lane journals carry the field when the lane awaits.

### Changed

- The marker's doctrine is rewritten: born at the write, never flipped, closed in the same breath by the resolving entry; the agent's own executions (the state and the board carry them) and the harvest (the audit's knowledge check carries it) are no longer threads.

## [0.40.0] - 2026-09-17

### Added

- The load's pages are budgeted twice: about 500 lines or about 40 KB, whichever binds first, ending each page before the block that would cross it, so a page stays under common harness output caps; the flow is unchanged (numbered pages, the map, the banners, the completion), the content identical, only the cut points move. A single block larger than the budget renders whole on its own page.
- The confinement law's sanctioned recovery: the harness's saved copy of a command's own truncated output is the agent's own output, sanctioned to read, read-only, the named file alone; the temp-file routing stays unsanctioned.
- The handoff's cold read is bounded: the map and the state page, the backlog section with its open tasks whole, the journal's tail, the knowledge tail when this period landed findings, and the audit; the full-body pass belongs to the next boot, a fresh context.

### Changed

- The docs carry the budgeted cut and the bounded handoff; the load dispatch pins a byte-oriented locale so the budget holds on every awk.

## [0.39.0] - 2026-09-17

### Added

- The recording commands: `session.sh append` takes one or more typed blocks in a single call and dispatches each by its first line (an entry to the journal, a finding to knowledge, a task to the backlog); `amend` replaces task fields; `flip` moves status across one or many slugs, with a done call landing one receipt that carries each slug's event and evidence; `drop` removes tasks with one record naming each; `next`, `refs`, and `close` cover the state's moves.
- One worker carries the acts: every form validates all inputs before any write, refuses loudly with the fix named, and re-emits the canonical block shape; the help rows name each form, its template, and its stdin.

### Changed

- The BIOS names the commands and the artifact terms, never the session files; the REFs stay pointer data.
- The lane files, the authorized surgeries, and the state's identity fields stay outside the command set by named decision; the audit remains the reveal instrument behind the commands.

## [0.38.1] - 2026-09-17

### Added

- The journal's folding practice: at a human-called chapter turn, entries may fold into a comprehensive digest carrying the chapter's synthesis and its decision sets whole; the digest's `CLOSES` fold the originals by reference and stand as the fetch map; folded entries leave the load, never the file.
- The reading path: a summary or a digest is an entry point, never the whole story; a reader who needs the detail fetches the original by its slug, one command away.

### Changed

- The journal grammar template and the record docs carry the same two ideas. The clauses ride a proving-ground run: a folded copy answered a twelve-question reconstruction set against the live record, ten of twelve at the skeleton bar, the rest supplied by the documented fetch path.

## [0.38.0] - 2026-09-16

### Added

- The load renders DONE task blocks compactly: the backlog section prints each completed block as its task line, `STATUS`, `OBJECTIVE`, and `DESCRIPTION`; open and statusless blocks render whole, and the backlog file itself is never edited, so the full body stays one resolve away. On the live record the section shrinks by roughly half while every reference keeps resolving.
- `resolve` accepts `backlog.md#<slug>`: one line prints the whole task block verbatim (past the load's compact render, since it reads the file), with the loud miss `ERROR: no such task`, malformed symbols refused through the supported set, and a missing backlog named.

### Changed

- The suite pins the new behaviors (the compact render and its drop set, the in-span note rule, the CRLF direction, the empty-present placeholder, the real-render field-count invariant, and the resolve backlog cases).
- The wrapper's help rows and the engine, load, and record docs carry both behaviors.

## [0.37.0] - 2026-09-16

### Added

- The session query family: `session.sh query` answers the ten foreseeable looks over session artifacts with one named form each (entry, group, anchors, finding, closure, units, refs-to, resolve, lane, search). Group and search snippets cut at 90 bytes, search stops at 50 lines with a trailing count, and every miss is loud: rc 1, zero stdout, a named error, never a plausible empty. A group thread renders deliberately uncapped, one line per entry, so a large thread streams whole.
- `session-query.awk` is the single engine behind the forms: BSD-safe awk, no dependencies, one argument shape per kind with validation before any output.
- The suite extends the canonical copy with the query cases, the fixtures, and the control mutation; a discrimination run against the pre-fix engine pins each guard to its case.

### Changed

- The BIOS and the manuals stop prescribing grep: `@query` carries `query units <repo>`, `query refs-to <session>`, and `query group <unit> <token>`; the anchor map grep in the manuals becomes `query anchors <unit>`.
- The wrapper's help table lists the query rows, and the README, the engine docs, and the record docs carry the family and its bounds.

## [0.36.2] - 2026-09-16

### Added

- The docs-discipline setup bundle ships: `examples/setups/docs-discipline/` carries a corpus-first documentation discipline: a typed-block corpus grammar, six POSIX instruments (the audit, the query engine and its CLI, the coverage and drift check, the nudge, and the close gate with a self-planted matrix), the authoring and drift rules, three rhythms (the workspace's work rhythm with the docs discipline, the authoring and drift procedures), a fictional two-repo sample, and an onboarding README. The bundle ships adoption-tested on a real single-repo corpus; the adaptations live in that record.

### Changed

- The bundle's README carries the calibration stance (the pack ships reference mechanics; the adoption reads the repo's structure and makes the structural remedies on the spot, recording the local deltas), the lane markings on the heavy steps, the SYNC preflights, the one-homed widened coverage filter, and the eight-scenario matrix.
- The seed's `section-refs` example re-points to a real unit doc.
- The workspace overlay pins the changelog naming discipline: no adopter, project, or personal names in the changelog's text; those live in the record.

## [0.36.1] - 2026-09-15

### Added

- The first setup bundle ships: `examples/setups/lane-isolation/` carries the on-demand worktree setup (the two overlay blocks verbatim from the workspace's own overlay, the `.worktrees/.gitignore` guard, and a plain-language README), and the README's docs index lists it beside the example rhythms. Per the human's call it ships unexercised: the setup reflects the configuration in force, its README marks it young, and the first real use still verifies the pattern.

## [0.36.0] - 2026-09-15

### Added

- The refs form on the load: `session.sh load refs <ref_1> ... <ref_N> [<page>]` streams those sessions read-only, each composed exactly as the unit load composes a reference (the notice, the knowledge, the live journal), in its own local pages with its own map, banner, and tail. The boot's declared `ref_sessions` composition is unchanged; this is the on-demand consult. Any existing session is nameable, a missing one refuses at rc 1, zero refs prints the usage, and a trailing numeric argument is the page. A session named `refs` stays reachable through the escape hatch `load refs refs`.

### Changed

- The unit load's ref composition and page loop are extracted into shared functions, so the refs form's bytes come from the same home as the unit load's and cannot drift. A non-numeric second argument on the unit form now refuses with the hint pointing at the refs form.
- The README's instrument table, `docs/the-engine.md`, and `docs/units-and-lanes.md` name the form.

### Fixed

- A `state.md` that is a directory, or otherwise not a regular file, now refuses cleanly in both readers: the unit load reports the missing state, the refs form reports no such session, and the field warns and still counts it, instead of a raw interpreter error.

## [0.35.0] - 2026-09-15

### Added

- The session toolbox: one entry point. `.contexture/scripts/session.sh` fronts the workers with a strict command table (`help`, `active`, `bootstrap`, `load`, `stamp`, `board`, `audit`, `index`); `session.sh help` prints every command's contract, so no one reads a script to learn one; the boot runs it after the overlays, and every worker's misuse output points at it.
- `session-active.awk`: the field in one call. Each ACTIVE unit with its slug, anchor, next action, and objective, then the closed count. A missing sessions directory prints `no sessions yet` at rc 0, a valid adoption start; a state matching neither status spelling, or unreadable, warns on stderr and still counts.
- `session-bootstrap.awk`: a fresh unit in one call. The folder, the state at `A0`, the three empty artifacts, and the folded `A1` receipt (fresh unit, objective, workspace git state); for new units the boot's load and stamp steps fold away.

### Changed

- The BIOS reads the wrapper form: `session.sh active` replaces the field grep; steps 5, 6, and 8 read `session.sh load`, `index`, and `stamp`; step 10 reads `session.sh bootstrap` and continues at the index; `@query` reads `session.sh board`; `@close` and `@handoff` read `session.sh audit`; `@layout` names the entry point and its help.
- The README instrument table, `docs/the-engine.md`, `docs/units-and-lanes.md`, `docs/adoption.md`, `docs/rhythms.md`, the ONBOARDING verify block, and the template samples read the wrapper forms; the ONBOARDING bootstrap procedure uses `session.sh bootstrap` with the folded receipt.

### Fixed

- The guard rails: any dash-leading argument, in any position, refuses at the entry point (the refusal table to stderr, rc 1, zero stdout), so awk's option parser never sees a flag; the wrapper anchors every command at the workspace root; `session-bootstrap` refuses brackets and quotes in `repos` and quotes in the objective, all with zero partial writes. The fresh review found the dash and working-directory classes (silent rc 0 reads, silent writes, and a silent `no sessions yet` from a subdirectory) and the harden pass closed them, covered by the suite.

## [0.34.1] - 2026-09-15

### Fixed

- The base keeps `branch/worktree` together and never says `worktree` alone: `templates/recipe.md`'s `BRANCH` comment drops to `# required`, and `docs/units-and-lanes.md`'s recipe paragraph reads the active `branch/worktree` with the working root in the write scope. A bare mention would read as an endorsement of the mechanism. The workspace overlay is untouched: there the choice is explicit by design.

## [0.34.0] - 2026-09-15

### Added

- The recipe grammar requires `BRANCH`: every recipe names the active branch the lane works on, with the worktree path, when one is used, sitting in `WRITE_SCOPE`. The fact is held to at write time by the template shape and the `@subagents` wording; it deliberately carries no worktree policy, so a dispatcher can give a lane the unit's branch or one of its own.

### Changed

- `docs/units-and-lanes.md`'s recipe paragraph is aligned.

## [0.33.0] - 2026-09-15

### Added

- The journal grammar gains the rhythm stamp: entries that advance a rhythm carry `RHYTHM: <name> <N> <GATE>`, a label of the process in force at the write (`RHYTHM: work 6 EXECUTE`). It is a born-state stamp, never updated, omitted by entries that do not advance the rhythm; the position rides the record's streams with nothing in state to maintain.

### Changed

- `@rhythms`'s contract carries the counterpart clause (its presence stamped on the advancing entries, never maintained), and `session-audit.awk`'s bracketed-field and inline-marker lists include `RHYTHM` so the `[RHYTHM: ...]` literal-copy fires. `templates/journal.md`, `docs/the-record.md`, and `docs/rhythms.md` are aligned.

## [0.32.2] - 2026-09-15

### Changed

- The knowledge map line states the boundary positively: findings are what is true, what was decided and why, or what was ruled out; intent to act takes the `@task` shape in `backlog.md`; developing ideas stay journal events. `statusless` is dropped: the schema states it by omission, and naming the dimension invites it.
- The backlog is a living queue: the declaration invitation gains its counterweight (`when unsure, declare; when the need dissolves, drop it`), the opening line names advance, update, and drop with the journal holding the history, and the evolution line loses its anti-drop read (`tasks can be added, updated, reordered, or dropped`).
- `templates/knowledge.md`, `docs/the-record.md`, and `docs/units-and-lanes.md` are aligned with both halves.

## [0.32.1] - 2026-09-15

### Fixed

- The boot load's continuation signal now survives multi-tool-call batching and tail truncation: every incomplete call opens with `LOAD INCOMPLETE (page N of M): keep calling until a page reads complete; do not start work from a partial record` and closes with `keep reading: session-load.awk <slug> <N+1> (K pages remain)`; the final page opens with `LOAD COMPLETE` plus the receipt stamp command and closes with `load complete: pages M/M`. `@boot` step 5 reads "keep calling until a page reads complete"; `docs/the-engine.md`, `docs/units-and-lanes.md`, and the README instrument table are synced.

## [0.32.0] - 2026-09-15

### Added

- `session-board.awk` opens with the board counts (`board <slug>: N live entries, M open tasks`), streams every live entry with its body whole, and closes with the open task slugs under their nudge line, `the entries say what happened; these say what remains`. A missing backlog is loud on stderr and nonfatal, reading `no backlog` in the opener with no tail; a missing journal remains fatal with zero stdout.
- `@backlog` gains the declaration line: the task is where intent survives the conversation; a worthless one costs a line, a missing one is unrecoverable; when unsure, declare. The `@interact` artifacts clause now reads `backlog as work is declared and tasks move`.

### Changed

- `journal-active.awk` renamed to `session-board.awk` and `journal-audit.awk` renamed to `session-audit.awk`; the BIOS call sites, the README instrument table, `docs/the-engine.md`, `docs/adoption.md`, the ONBOARDING verify block, and the report and recipe template samples read the new names.
- `@refresh` reads the board first, its open-task list the status checklist, and calls `session-audit`; `@close 3` and `@handoff 2` read `session-audit.awk`.

## [0.31.0] - 2026-09-14

### Added

- `session-load.awk` is the boot load as a script-side pager: every invocation prints the map (the sections with their line ranges and page spans) plus one page, and the last line carries the next call while pages remain. The sections are state, backlog, knowledge, the live journal, and any `ref_sessions` (knowledge and stream under read-only banners), ending with the write-scope trailer. Pages cut only at block starts near 500 lines, so a body never splits; small units end at one page with no nudge.
- `session-stamp.awk` writes the load receipt: it derives the next anchor from `state.md`, rewrites `current_anchor`, and appends the anchor line with the attention verbatim, refusing empty, whitespace-only, or newline attention, malformed anchors, and non-ACTIVE state with no partial write.

### Changed

- `journal-active.awk` and `journal-audit.awk` accept only the session slug; a path, the legacy double path, extra arguments, and the refs flags all fail loud with a usage line and rc=1. `journal-active.awk` stays as the updated board.
- `rhythms-index.awk` gains its shebang and defaults to `.contexture/rhythms/` with no arguments; arguments and a missing directory fail loud.
- The BIOS call sites and the documentation read the executable form, `.contexture/scripts/<name>.awk <slug>`: `@boot` steps 5, 6, and 8, `@query`, `@close 3`, and `@handoff 2` in `AGENTS.md`; the README instrument table (five instruments, one form each); `docs/the-engine.md`, `docs/units-and-lanes.md`, `docs/adoption.md`, and `docs/rhythms.md`; the ONBOARDING verify block; the report template's sample.

### Fixed

- The silent-empty class (the v0.29.3 trap): a wrong invocation produced an empty stream at rc=0, a failure shaped like success. Every script now fails loud on a wrong invocation; `session-load.awk` surfaces the composed helper's exit status, so a broken helper fails the load instead of printing the success-shaped `(no active entries)`; dash-leading slugs are refused across the scripts.

## [0.30.1] - 2026-09-14

### Added

- Added `docs-sync` law and `docs sync` requirement to ship breath in `AGENTS.workspace.md`, ensuring all changes to base mechanics, scripts, templates, or governance audit and update README.md and relevant docs/ before release.

### Changed

- Documentation updated across `docs/the-record.md`, `docs/the-engine.md`, `docs/units-and-lanes.md`, and `README.md` to document `ref_sessions` in `state.md`, multi-session reference streaming in `journal-active.awk`, and session slug support across scripts.

## [0.30.0] - 2026-09-14

### Added

- Sessions support linking read-only reference context via the optional `ref_sessions` field in `state.md`. Boot loads knowledge from referenced sessions fully and streams active journal entries, preserving read-only isolation while providing grounding across sessions.
- `journal-active.awk` supports multi-session reference streaming via `-v refs=1` and `-v refs_only=1`, automatically resolving `ref_sessions` declared in `state.md` and printing a clear read-only delimiter reminder banner.
- `tools/` ignored by default in `.gitignore` for workspace-local utilities.

### Changed

- Script ergonomics: `journal-active.awk` and `journal-audit.awk` accept session slugs directly without requiring full file paths or legacy double paths.

## [0.29.9] - 2026-09-13

### Changed

- The Core concepts section in the README reformatted from a markdown table into clean, lean sub-headings, improving mobile readability and eliminating table wrapping friction while keeping plain-language definitions.

## [0.29.8] - 2026-09-13

### Added

- The Installation section in the README gains a "What happens next?" lifecycle walkthrough explaining the 3-step sequence after the bootstrap prompt: automated unit folder creation, natural language interaction, and millisecond cold-boot recovery on context compaction.

### Changed

- The Core concepts section replaced its verbose cards with an intuitive 4-row plain-language table, eliminating academic vocabulary and presenting immediate concrete utility for Units, Lanes, Rhythms, and Overlays.

## [0.29.7] - 2026-09-13

### Changed

- The README sections and in-page navigation list reordered to prioritize motivation and adoption: Why contexture leads first, followed immediately by Installation, Architecture, Core concepts, and Docs.

## [0.29.6] - 2026-09-13

### Changed

- The README in-page navigation bar switched from an inline horizontal row to a compact vertical bullet list for cleaner mobile and desktop rendering.

## [0.29.5] - 2026-09-13

### Changed

- The README gains a single-line horizontal in-page navigation bar right after the opening triad line, allowing readers to jump directly to Architecture, Core concepts, Why contexture, Installation, or Docs without scrolling.
- The "Quickstart" section heading in the README is renamed to "Installation" to match standard developer scanning and search conventions on GitHub.

## [0.29.4] - 2026-09-13

### Changed

- The README is refactored into a fast, visual storefront based on reader feedback: opens on a blunt two-sentence value proposition passing the 5-second test, visualizes traditional compaction against contexture memory across five dimensions, consolidates root governance and the drawer into a unified architecture tree, introduces scannable concept cards with concrete functional definitions linked to docs/, condenses the architectural triad, and provides an unambiguous 60-second quickstart while pruning 32 lines of redundant narrative prose.

### Added

- `AGENTS.workspace.md` gains the `background-subagents` law under `@laws`: subagents and lanes run strictly in the background; the turn ends immediately at launch and never blocks the conversation or polls for completion.

## [0.29.3] - 2026-09-12

### Fixed

- The bracketed-marker trap: AGENTS.md @journal and the journal, backlog, and knowledge templates now spell optional fields bare, with "optional" in the comments, and the dialect line states that brackets wrap optional values, never field names. Agents had copied the bracketed field list literally while the audit recognized only the bare form, so real threads vanished from the open-thread tail with rc=0.
- journal-audit.awk adds a BRACKETED FIELD defect class (a "  [FIELD: ..." line) with the line number and a nonzero exit, so the malformed copy can no longer hide; null-checked with the planted form, and the bare form keeps the tail intact.
- Two comment dashes in the scripts removed per the dashes rule.

## [0.29.2] - 2026-09-12

### Fixed

- The dashes rule swept the older surfaces: 148 spaced hyphens used as punctuation replaced with colons, semicolons, commas, or parentheses across AGENTS.md, the templates, CHANGELOG.md, ONBOARDING.md, and the example rhythms. Line-start list markers and the Keep a Changelog heading separator stay as classified syntax; the residual classified scan is empty and no em or en dashes remain.
- `.gitignore` whitelists `examples/`, which has been tracked since v0.27.1 but was not whitelisted, so new files there could not be staged normally.

## [0.29.1] - 2026-09-12

### Changed

- The README states the design's three properties out loud: the first screen's footer carries "lightweight, abstracted, extensible", and a section after "Why it works" unpacks each (lightweight by construction, abstracted by design, extensible without forks).

## [0.29.0] - 2026-09-12

### Added

- `docs/`: the detailed manual, one page per area, composed from the grounded record by parallel lanes: the record, the engine, units and lanes, rhythms, overlays, and adoption. The README's Docs index links them.
- The README's "Updating it" section: the update procedure `AGENTS.md` @update points at (the version header, tags, the CHANGELOG read, the workspace read, the derived payload, verification with `ls-tree` plus a `cmp` per file, the MAJOR overlay review).

### Fixed

- `ONBOARDING.md` now names the example rhythms at their real home, `examples/rhythms/` (moved there in v0.27.1).
- The README's instrument table reads "in one command, one stream" for `journal-active.awk` (it runs two internal passes).
- Two spaced hyphens removed per the dashes rule: `AGENTS.workspace.md` (the installs law) and `.contexture/templates/overlay.md` (the @replace note).
- `.gitignore` whitelists `docs/`.

## [0.28.0] - 2026-09-12

### Changed

- The README is rewritten as the public face: a skimmable tour that opens on the compaction collision (a faithful summary against the surviving record), then moves through the agent's return, the human workflow and its token economy, the unit of work, delegated work, rhythms, the engine, overlays, why it works, what it is not and who it is for, adoption, and the docs index. The guide it replaces stays in git history and seeds the docs pages.
- The AGENTS.md version header names v0.28.0 (its separator reads a colon now, per the dashes rule).
- `.gitignore` whitelists `LICENSE`.

### Added

- `LICENSE` (MIT) at the root; the README deliberately carries no license text and no status line, so the file is the canonical place.
- The documented direction for `docs/`: one page per system area, linked from the README's index as they land.

## [0.27.2] - 2026-09-12

### Fixed

- The backlog REFS restriction lifted: `REFS` may name any artifact exactly (`file#symbol`), matching the backlog and recipe templates that already allowed it; the spec-stands-alone rule remains (a ref navigates, never substitutes for the meaning). The knowledge REF rule is unchanged (append-only surfaces only). AGENTS.md and README aligned.

## [0.27.1] - 2026-09-11

### Fixed

- The example rhythms moved from `.contexture/examples/` to the root `examples/`: reference material belongs outside the drawer, so updates never propose syncing it into adopted workspaces.
- The update payload is now explicit: `AGENTS.md` + `.contexture/templates/` + `.contexture/scripts/`; adoption material (`.contexture/ONBOARDING.md`, `examples/`) is used once at adoption and never re-synced; workspace-owned `.contexture/sessions/` and `.contexture/rhythms/` are never touched (README, ONBOARDING, and the sync guidance aligned).

## [0.27.0] - 2026-09-11

### Added

- `.contexture/examples/rhythms/{work,debug}/`: example rhythms with per-folder READMEs explaining them in plain terms; the work README states its token-heavy, multi-lane nature and its fit for cheaper, decent models (structured flow and redundancy closing the gap to frontier models).
- ONBOARDING: when no team rhythm emerged by the plan's end, the example rhythms are offered as the starting set; on confirmation they are copied into `.contexture/rhythms/`.

## [0.26.0] - 2026-09-11

### Added

- The session audit: `journal-audit.awk` now also flags unharvested KNOWLEDGE flags, DONE tasks without their `backlog/<slug>: DONE` event, and IN_PROGRESS tasks absent from `state.md`; siblings derived from the journal path, single-arg invocation unchanged, any finding exits nonzero (the `@close`/`@refresh`/`@handoff` gate).

### Changed

- `@rhythms`: a gate closes by its artifact: DECIDE by the backlog, VERIFY/LAND by the completion receipt carrying its evidence, REFRESH by the harvest; a gate closed by memory is debt.
- `@backlog`: the completion event carries its evidence: the command run and its observed result.
- The audit's defect classes are named at `@close` and in README (unharvested KNOWLEDGE, DONE-without-event, IN_PROGRESS-absent-from-state).

## [0.25.0] - 2026-09-11

### Added

- Law `@laws#workspace-confinement`: the current workspace (the repo/worktree the agent was started in) is the boundary; never read, write, search, or otherwise reach outside it unless the human specifically asks for that act; an apparent outside need stops and asks; the agent never roams.

### Changed

- The laws are slug-addressed: ordinals dropped, each law reads `slug: statement` (`source-of-truth`, `load-only-needed`, `writer-holds-volume`, `process-free`, `compose-from-record`, `verify-before-close`, `harvest-the-human`); a law is referenced as `@laws#<slug>`; slugs are unique across the merged base + overlays; overlays append freely with no renumbering (the overlay laws keep their texts minus the ordinals). The live references were swept (AGENTS.md, README.md).

## [0.24.2] - 2026-09-10

### Changed

- The references practice applied to the handoff chain: @handoff step 1 names its target (@close 1-3), and @refresh's caller list reads "shared by rhythm boundaries, @close, and @handoff"; the handoff runs the refresh (and the harvest) through the close path.

## [0.24.1] - 2026-09-10

### Changed

- The sync procedure is derived, never listed: adoption and updates copy what the upstream tag tracks (`git archive <tag> AGENTS.md .contexture/`), verified with `git ls-tree` plus a cmp per file. No manifest to maintain; the tag's tracked set is the synced set, and the drawer holds what the convention uses (the synced set plus the workspace's sessions and rhythms), nothing else. README and ONBOARDING aligned.

## [0.24.0] - 2026-09-10

### Changed

- The convention's files move into a `.contexture/` drawer: `templates/`, `scripts/`, `ONBOARDING.md`, `rhythms/`, and `sessions/` live there; `AGENTS*.md` stay at the root for harness loading and point into the drawer for the rest. Workspace-owned files keep their root layout. In the source, the drawer is whitelisted while `.contexture/rhythms/` and `.contexture/sessions/` stay untracked; each adoption decides its own tracking. Every base pointer (AGENTS.md, README.md, ONBOARDING.md, the grammars, the script usage comments) reads the drawer spelling.

## [0.23.2] - 2026-09-10

### Changed

- The harvest moves into @refresh: it runs at every rhythm boundary and inside @close: every open flag proposed as one candidate, landed with approval, closed by reference; frequent small harvests replace the rare batch. @close's step 4 is gone (its period-scoped grep was the hole that let older flags hide); @close now reads refresh, stray audit, journal audit, stays ACTIVE. Every "(@close 4)" reference in the base now reads "(@refresh)"; README aligned.

## [0.23.1] - 2026-09-10

### Changed

- Reference sweep applied to the base: "the harvest" cites (@close 4), the default-loop mentions cite @rhythms (@boot step 9, @interact), and README names the four record files it points at.

## [0.23.0] - 2026-09-10

### Added

- The references practice in @record: a pointer names its target exactly: the section and step (@close 4), or path#symbol (journal.md#slug); a vague prose mention is a defect. README's dialect section aligned.

## [0.22.1] - 2026-09-10

### Changed

- @backlog's container charge reworked: IMPLEMENTATION DETAILS carries the specification and the execution blueprint: the requirements and decisions the change must honor, and how it lands. The abstract enumeration is gone; the readiness bar and the no-placeholder rule still enforce executability. README aligned.

## [0.22.0] - 2026-09-10

### Changed

- The default design loop runs `@refresh` explicitly as its final step: when no rhythm is invoked, the loop is DISCUSS -> DECIDE -> BACKLOG -> EXECUTE -> VERIFY -> REFRESH. README aligned.

## [0.21.0] - 2026-09-10

### Added

- `@refresh`: the artifact sweep factored out of `@close` and shared by rhythm boundaries: the events journaled, the backlog statuses advanced, `next_action` refreshed (one terse pointer, overwritten never prepended; the WHY rebuilds from open items + GROUNDED IN + live findings), settled verdicts flagged; the journal audit run, what it flags fixed; nothing closes there. `@close` step 1 calls it, then closes the period's done events by reference.

### Changed

- README aligned: the Close section names the refresh first, and the boot walkthrough's step 9 matches the base: the invoked rhythm, the matching rhythm on its trigger, or the default.

## [0.20.1] - 2026-09-10

### Added

- `scripts/rhythms-index.awk`: the rhythm selection index: one line per rhythm (name, path, `use when:`, activation), grammar-aware, defaulting a missing activation to propose.

### Changed

- The boot loads the rhythm index (@boot step 6): the trigger lines are the selection index, and rhythm bodies load only on selection; @boot step 9 continues on the invoked rhythm, the matching rhythm on its trigger, or the default. This completes v0.20.0's trigger/activation feature with its load side.
- README aligned: boot step 6, the files table, and the rhythms section note the index.

## [0.20.0] - 2026-09-10

### Added

- @rhythms gains two contract fields: `use when:` carries triggers only: a workflow summary becomes the shortcut agents follow instead of the steps; `activation: propose | auto` decides whether the agent proposes the matching rhythm before applying it (the default) or applies it on trigger after the team opts in, the @interact gates still holding.
- @backlog gains the readiness bar, the activation scan, and the no-placeholder rule: a task marked IN_PROGRESS is executable as written; before activation the executor scans the task (placeholders, checkable criteria, resolving REFs); a failing task returns, never execute around a gap.
- @subagents gains the lane boot and the load receipt: lanes read the overlays, state, backlog, knowledge, the recipe, and every REF it names (read-only; session surfaces are never lane-written); the first journal entry lists the refs loaded, and an unresolved REF is a brief defect; pause-ask or stop and report, never work around the gap.
- @interact carries the recording invariant for all session artifacts (journal at the event, backlog as tasks move, state as position changes, knowledge verdicts flagged as they settle) with see-pointers to their sections and shapes in @record/templates/.
- ONBOARDING.md gains the @close phase: delete it once the adoption closes; it is the procedure, not the convention; the @layout line annotates the file as deleted when the adoption closes.

### Changed

- @interact revised: the dialogue resolves intent, constraints, and approach; the restate carries the intended approach and its tradeoffs; the confirm gate is never skipped, however small; a discovery that outgrew the confirmed intent halts back to confirm.
- @subagents drift redefined: a decision within the brief is the lane's; a wall or a decision beyond it is drift: pause and ask for steering where the harness supports it, abort the fallback; the action trace is the exact stopping point, so a steer continues live and a re-dispatch resumes from the folder. Journals land as things happen, never batched; only task receipts batch. Parallel lanes only for independent domains; shared state or ordering means sequential.
- @rhythms contract adjusted: human-invoked or agent-selected on its trigger.
- README.md rhythm section aligned with the trigger and activation fields.

## [0.19.1] - 2026-09-09

### Changed

- Base @git decoupled from gitignore policy: removed the mandatory private paths prescription (sessions/, rhythms/, AGENTS.local.md) for standalone repositories. The gitignore strategy is decided per topology and team choice at onboarding (whether to track or ignore sessions/rhythms is left to the user), eliminating the contradiction between base @git and ONBOARDING.md.
- README.md and ONBOARDING.md aligned to reflect team choice on tracking or ignoring sessions/rhythms rather than prescribing a mandatory ignore list.

## [0.19.0] - 2026-09-08

### Added

- `backlog.md` replaces `plan.md` across contexture as the unit's actionable work declaration. Structured as a living queue of `@task <slug>` blocks with STATUS (`TODO | IN_PROGRESS | DONE`), OBJECTIVE, REFS, and dedicated containers for substantive technical detail: DESCRIPTION :: (problem statement, scope, context), ACCEPTANCE CRITERIA :: (verifiable done conditions), and IMPLEMENTATION DETAILS :: (technical blueprint, code locations, schemas, logic, edge cases).
- New `@backlog` section in AGENTS.md establishes the living task queue doctrine: non-destructive task evolution (mid-stride pivots, ad-hoc bug fixes, and new work insert or append as fresh `@task` blocks without destroying or recomposing uncompleted tasks), explicit containers for technical depth, grounding in persisted surfaces via REFS, and progress tracking.

### Changed

- Base layout and record maps: `plan.md` retired; `backlog.md` declared as the task backlog surface.
- `@boot` step 6 loads `backlog.md`; step 10 bootstrap next_action becomes "backlog the first task".
- Default design loop rhythm updated: step 3 becomes `BACKLOG` (intent updates `backlog.md`; next_action points to active task); step 4 executes active task; step 5 verifies task acceptance criteria.
- Unit close triggered when backlog completes (`STATUS: DONE` across tasks and unit exit criteria met).
- Templates: `templates/backlog.md` authored with official grammar and filled sample; `templates/plan.md` removed.
- README.md and ONBOARDING.md aligned: Plan sections replaced with Backlog sections, detailing the backlog mental model, `@task` grammar, non-destructive evolution, and dedicated containers.

## [0.18.0] - 2026-09-08

### Added

- Two new workflow sections in the base. @journal teaches the mechanism instead of a record-type list: the journal rebuilds the working context from scratch (a fresh boot loads the active entries and nothing else), events land at formation (work beats never wait for interaction beats), an entry carries its substance (what happened, the result, why the next step follows), and the dialect's why (the token-efficient form preserves the context window while minimizing info loss, so completeness is cheap: record fully, without worry). @plan carries the composition workflow: the plan composes from the record, and GROUNDED IN references the persisted surfaces only (journal items, lane reports, knowledge findings, never a volatile file) so the plan reads with the full picture no matter when it is read.
- The handoff gains the cold read: run journal-active.awk and read the stream as a fresh boot would: the record must reconstruct the position without the conversation; while the context is still full, improve the quality and fix what was missed. The gaps close now, never after compaction.

### Changed

- Law 3 reworded to the generic principle: the schema holds the shape, the writer holds the volume; guidance names what deserves the record, never how much; token efficiency is the dialect, never a cap on content; omit ornament, never substance. A field report drove the release: an agent investigated a workspace thoroughly but wrote a thin plan and an empty journal while the comprehensive design lived only in chat prose; compaction killed the prose and the session was unrecoverable. The convention's terseness invitations had been restricting content, not form.
- @record slimmed to the map: what each artifact records and why, one line each, with pointers to the workflow sections; the poured details moved to @journal and @plan.
- scripts/journal-dangling.awk renamed scripts/journal-audit.awk: the role outgrew the name (four malformation classes plus the open-thread tail). The close step reframes it as a repair instrument: fix what it flags and fill what is missing before the period ends.
- The templates swept of volume prescriptions and given importance guidance instead: the plan grammar guides its elements and leaves the rest freestyle under the generic nudge (record comprehensively), the journal WHAT carries the event's substance, report DETAILS omit ornament but never substance, and state.md's terseness is declared as design (the map, not the content). No surface the agent fills mentions thickness: naming the dimension creates a decision point, and any mention biases.
- The README and ONBOARDING align: the plan and journal sections carry the composition and reconstruction stories, and the files-written section states the shape/volume split.

## [0.17.0] - 2026-09-07

### Changed

- The boot trigger is positional, not semantic: the first message of a fresh context is a boot by definition, whatever its shape: a boot request, a dumped task, a question. The boot reads the message as the move signal, fields the active units with one grep, matches the message against them, and proposes the move (continue the close match or bootstrap a new unit) waiting for the answer before anything works. A field test caught an agent jumping straight to work on a dumped message and skipping the boot entirely: semantic triggers have a base rate; positional ones do not.

## [0.16.6] - 2026-09-07

### Changed

- The dangling audit sees the grammar. It now flags three malformation classes it was blind to (dateless entry slugs, inline `[THREAD:` / `[KNOWLEDGE:` markers on @entry lines, and closers with no valid date-slug target) each with its line number, and exits 1 on any of them. A field sample proved the old audit passed a journal full of broken entries vacuously: its green was noise. The fix flow is agent-driven: the audit reveals, the agent executes the refit, the re-audit verifies clean.

## [0.16.5] - 2026-09-07

### Added

- The onboarding record lifecycle: the adoption session bootstraps at phase 1 and every phase journals as it happens; the record carries the whole history: findings, proposals, verdicts, changes. A field test caught the session bootstrapped empty at the last phase, the entire adoption story left unrecorded.
- The default rhythm runs the execution: at the verdict, the confirmed plan lands in plan.md, next_action points at the first step, every step's completion journals and advances next_action, drift REPLANs in the same breath: the adoption is the convention's first customer and its first demonstration.

### Changed

- @verify slims to the live record: the queries run against the journal that has existed since phase 1, and the review covers the adoption record alongside the diff.

## [0.16.4] - 2026-09-06

### Changed

- @propose runs in two segments, each ending at a gate that hands control to the human and waits: ask in chat and end the turn; the gate is the tool loop's exit, never skipped, never merged. Segment one presents the brief and the findings and gates the plan preparation; segment two pre-plans, forwards the open questions through the harness's question tool when it has one, and gates the final verdict on the updated plan. A field test caught the loop running through the whole proposal to the approval ask: the gate is the exit the loop was missing.

### Removed

- The proposal file and its cleanup step: the presentation rides in the gate questions and the question bodies, and nothing needs persisting.

## [0.16.3] - 2026-09-06

### Added

- The brief as the proposal's opening field: what contexture is, what it promises, what it tries to solve, what it provides, and what this workspace gains against its current setup, written for a human who knows nothing about the repo and grounded in the assessment's findings. The proposal file opens with it.

### Changed

- The pre-plan and the final plan land as a file: onboarding-proposal.md at the repo root, prose only, every question naming the path, the verdict question repeating it and summarizing the changes, the file removed after the verdict. Six field tests proved the channel split: files and the question tool always arrived; chat prose mid-execution never did.

## [0.16.2] - 2026-09-06

### Changed

- @propose became an ordered sequence: the pre-plan presents in prose first, the open questions go against the plan the human just read, the plan updates per the answers with the changes presented, and the final verdict lands on the updated plan only. A field test caught an agent requesting approval for a plan it never presented: parallel rule lists carry no order, and order-sensitive procedures need numbered sequences.

## [0.16.1] - 2026-09-06

### Changed

- The proposal's two audiences split. The filled grammar is the working copy; tmp holds it; the human reads proper prose, the same content organized by the shape's sections, never the raw dialect.
- The open questions forward through the harness's question tool when one exists, so the human answers in place; free text when the harness has none.

## [0.16.0] - 2026-09-06

### Added

- The onboarding proposal grammar, inline in ONBOARDING.md. The PROPOSE phase fills a fixed shape whose fields are contexture's features: copy set, overlay material, local preferences, rhythm extractions, sessions handling, symlinks, gitignore strategy, deletions, untouched, and the open questions; every field answered, none stating none. Four field reports showed prose coverage is stochastic: features became fields, and filling the shape walks them all deterministically. The shape lives in ONBOARDING.md itself, a one-shot artifact, not a recurring template.

### Changed

- @propose slimmed to the gate: no write before the verdict, the completeness rule, ambiguity at the proposal; the structure delegated to the @proposal grammar.

## [0.15.0] - 2026-09-06

### Added

- The rhythm placement principle, declared in the base. The per-turn surfaces carry interaction rules only; work patterns are rhythm material: extracted from the instruction stack at onboarding, proposed as they emerge. Until now the principle lived only in contexture's own session knowledge and never shipped, which is why onboardings kept missing workflow extractions.
- The destination buckets in the onboarding plan. The installation plan organizes the moves by destination home and answers each explicitly (overlay material, rhythm extractions, deletions, untouched); an empty home states none. The question can no longer be skipped silently: the extractions answer is on the page for the human to challenge.

### Changed

- The README's rhythms section carries the delivery split and the onboarding move: interaction rules need every-turn delivery, work patterns need per-boot delivery in rhythms/, so workflows found in a workspace's instruction stack are the first rhythm candidates.

## [0.14.1] - 2026-09-06

### Changed

- The anchor bump is defined at the boot step where it happens: a boot is a fresh context load (compaction, session restart), never a turn boundary; turns inside one working context journal under the standing anchor. Twenty anchors stamped inside a single continuous context revealed the ambiguity between the boot-side bump and the close-side period.

## [0.14.0] - 2026-09-06

### Added

- The onboarding agent now knows the convention whole before mapping: it reads the base AGENTS.md and the upstream README completely (ONBOARDING.md is the procedure, not the convention) and the README carries the philosophy behind every judgment the mapping makes.
- The destination-driven mapping. The agent walks the convention's sections one by one against the workspace's material (for each capability, what feeds it, what conflicts with it, what belongs there) instead of scanning a file list. Migration follows the destination: a step-by-step workflow living in a workspace's AGENTS.md surfaces as a rhythm candidate because the agent walked the rhythms section knowing what rhythms are for.

## [0.13.2] - 2026-09-06

### Removed

- `templates/changelog.md`. The changelog's shape is the external Keep a Changelog standard, stated in this file's own header, and its contexture-specific rules (the ship-breath timing and the tag-range completeness) live in the workspace overlay's git section. The template was a second home waiting to drift, not a grammar to pin.

## [0.13.1] - 2026-09-06

### Changed

- The onboarding assessment grounds in the workspace's self-description: the existing AGENTS.md and its derivations are read first and whole as the guide to the workspace's rules, and the sweep covers only what the stack misses (contributing guides, style and lint configs, CI rules, documentation conventions). The assessment maps every rule surface against the incoming convention (contradicting, overlapping, or complementing) and the plan must carry a resolution for each: migrated, superseded, coexisting, or flagged for the human. The agent asks freely what only the human knows (resolutions, history, intent) and presents the open questions beside the plan, never burying assumptions.

## [0.13.0] - 2026-09-06

### Added

- The PROPOSE phase in the onboarding flow. The onboarding agent derives everything detectable from the repository on its own (topology, instruction surfaces, harnesses) presents the derived installation plan, and writes nothing before the human's verdict; ambiguity surfaces at the proposal, never mid-execution. Execution is strictly bound to the confirmed plan: drift halts and re-confirms.

### Changed

- The onboarding phases restructured from a linear execution script into the convention's own design loop: ISOLATE, ASSESS, PROPOSE, EXECUTE, VERIFY: the human sees the plan before the writes, not only the diff after them.

## [0.12.0] - 2026-09-06

### Added

- The update nudge, frozen into the base. AGENTS.md gained a standalone `@update` section, one line that will not change: the base evolves upstream, and the upgrade guidance lives in this README's Updating section, fetched fresh from upstream at every update. The layering is the design: the nudge points at the README, the README carries the guidance and directs to the CHANGELOG, so the update strategy can evolve without downstream bases ever changing.
- The Updating guidance: updates are judgment, not a script. The agent reads the CHANGELOG between its installed version and the target, reads its own workspace (overlay @replace blocks, live sessions, in-flight artifacts), decides (adopt, migrate, or wait) and verifies with the workspace's own instruments. The copy commands are means in the agent's hands, never a prescribed pipeline.

### Changed

- The README's adoption step now carries the Updating guidance instead of a one-sentence copy instruction.

## [0.11.0] - 2026-09-06

### Added

- The subagent journalism contract. Lane journals now record one line per state-changing action: a file written, a command whose result was not the obvious one, a claim formed, a decision point, a drift notice, each carrying the action, the result, and why the next step followed. Task receipts batch at completion. The journal is the audit trail and the resumption surface, and the reasoning shows in the action lines without a separate reflection field.
- The dispatcher's one-window rule. The dispatcher reads the lane's report, never its journal: the report must be self-sufficient, and a thin report triggers re-dispatch rather than journal-mining. Both clauses live in the base subagent section and the recipe template's outputs grammar.

### Changed

- Five changelog sections (v0.1.0, v0.3.0, v0.3.1, v0.4.0, v0.4.1) were enriched from git history: the record's narratives stayed the spine and the tag ranges supplied the detail the record lacked. The first enrichment lane crashed to a harness concurrency limit mid-task, and the resumed instance continued from the action journal without rebuilding, which made the crash-to-resume seam the contract's first live proof.

## [0.10.0] - 2026-09-06

### Added

- The changelog itself. This file was reconstructed retroactively from the session record: a dispatch lane read the entire journal (including folded entries, which closures remove from the boot load but not from the file), mined the twelve released versions, and drafted every section below. Seven versions graded COMPLETE and five THIN, none ABSENT: the record carried the narrative for every release, and git history was needed only to resolve version-to-commit boundaries.
- The release pipeline. Every ship now lands as one breath: commit, push, an annotated git tag, and the changelog section. The tag is the mechanical release anchor, so the commit range between two tags is the release's contents, derived from git and incapable of drifting. The discipline lives in AGENTS.workspace.md next to the version-bump law.
- templates/changelog.md, pinning the section grammar that the ship breath fills.

### Changed

- .gitignore whitelists CHANGELOG.md alongside the other shared roots.

## [0.9.0] - 2026-09-06

### Added

- The boot ground check. Every boot grounds in git before trusting the record: the working tree status and the upstream delta are read first, and uncommitted changes or unpushed commits are reconciled before work continues. When git and the session record disagree, git wins, and a mismatch is journaled as work rather than noted and forgotten.

### Changed

- The boot sequence was renumbered to ten steps, and the README boot section and its walkthrough example were aligned with it.

## [0.8.0] - 2026-09-06

### Added

- The plan completion stamp. A plan carries a born-state `COMPLETED: true` marker, stamped once when its final step lands and never flipped afterward. An absent stamp means the plan is still executing. The stamp replaced a proposed two-state status field after the verdict that one write per plan lifetime halves the bookkeeping.

### Changed

- The plan template, the base record section, and the README were aligned with the stamp.

## [0.7.0] - 2026-09-06

### Added

- The thread and receipt doctrine for the journal. Entries split by what they await: a thread, meaning an entry that awaits a resolution, carries a `THREAD: true` marker from birth and closes in the same breath as its resolution; a receipt, meaning the final word on a completed fact, carries no closer obligation and stays open as the boot's context trail.

### Changed

- The dangling-closer audit script now prints the open thread tail beside the dangling check. A missing closer had previously left no trace, so a clean exit read as journal health while resolved entries sat unclosed.
- The period-end stray audit narrowed to open threads, and the handoff verification expanded into a sweep of the whole open list that catches forgotten thread markers.
- The README journal, close, and handoff sections were aligned with the doctrine.

## [0.6.0] - 2026-09-05

### Added

- Lane encapsulation for dispatched subagent work. Every dispatch now lives in a dedicated lane folder holding its recipe, journal, and report together. Lanes journal execution incrementally in the lane folder, and a re-dispatch resumes from that folder after a crash, timeout, or context exhaustion. The dispatch contract mandates sliced context: exact file references, one fact per line, and no broad folder dumps.
- A token-efficient recipe contract. The recipe template was rewritten around sequenced tasks with exit criteria, strict context slicing, and co-located outputs.
- A strengthened report contract. The report template now mirrors the recipe's tasks, requires an epistemic mark on every claim, and replaces freeform narrative with dense structural detail and typed residual risks.

### Changed

- The parallel recipes and reports directories were replaced by lane folders across the base convention, the README, and the templates.
- Consistency remediation landed across the README and ONBOARDING after a dedicated audit lane.

## [0.5.0] - 2026-09-05

### Changed

- Knowledge findings are statusless. The STATUS field was removed from the knowledge template, the base record and query sections, and the README. Every finding that lands in knowledge is already a settled decision, so the field carried no information; supersession is handled forward-only by the SUPERSEDES reference. The shape change was declared breaking and released as a major bump.

## [0.4.1] - 2026-09-05

### Changed

- Artifact maintenance is decoupled from rhythms. The rhythm contract now states that a rhythm replaces task progression only, while the artifact invariants (@record, @laws: journaling transitions, advancing `next_action`, harvesting verdicts) hold across every rhythm. The default rhythm was reframed from a six-step loop that braided journaling, verdicts, and knowledge landing into plan execution, to the task milestones: discuss, decide, plan, execute, verify.
- README and base consistency fixes landed from an audit lane: the git guidance became topology-aware (parent workspaces deny by default, standalone repositories append the private paths), the handoff section names `scripts/journal-dangling.awk` and its exit-0 check, the phantom grep example in the boot walkthrough was replaced by the closure stamp the load pass actually collects, the boot step count was corrected to the eight active steps, the engine reads bash, awk, and grep, manual adoption gained the script permission step, and the stale references, the BIOS mention among them, are gone.

## [0.4.0] - 2026-09-05

### Added

- ONBOARDING.md, a five-phase agentic onboarding flow: isolate, assess, configure, symlink, verify, each phase a concrete procedure. Isolate starts from a dedicated branch, never from main; assess reads the repository topology and the existing instruction surfaces; configure installs the base assets, migrates standing instructions into the overlay and the personal amendments, and adapts the gitignore; symlink wires the harness entry points to `AGENTS.md`; verify proves the install with a bootstrap session, the query scripts, and a clean boot. It carries the topology-aware gitignore guidance and the instruction migration steps for adopting the convention into an existing repository.

### Changed

- The README's adoption guidance was rebuilt around topology: the deny-by-default gitignore detail moved to onboarding where the repository topology is assessed, an adopting agent is pointed at `ONBOARDING.md` as the executed path, manual adoption starts on a dedicated branch, and wiring the harness symlinks entered the adoption steps. The base layout gained the ONBOARDING.md line, and the gitignore whitelist named ONBOARDING.md alongside the other shared roots.

## [0.3.1] - 2026-09-05

### Removed

- The opinionated rule that pushed only on explicit instruction was removed from the base git section: a one-line removal plus the version bump, shipped as the standing versioning law's patch case, wording not shape. Workflow restrictions of this kind belong to team overlays, not to the shared base.

## [0.3.0] - 2026-09-05

### Added

- Cross-platform query scripts. `scripts/journal-active.awk` streams the active journal entries with complete bodies in a single command: the first pass memorizes every closure target, the second streams the bodies no closure names. Slug matching is uppercase-tolerant because testing exposed that the inline pipeline's lowercase-only regex had been silently missing uppercase slugs. The script runs as a single awk process, with no temp files, subshells, or process substitution, so it behaves identically on macOS, Linux, and Git Bash. `scripts/journal-dangling.awk` audits closure references in a single pass and exits nonzero with line numbers on dangling closers. Both were tested against two journals, and the audit caught two date-typoed closers in a second workspace's journal, proving its teeth.
- Harness entry symlinks. `CLAUDE.md` and `GEMINI.md` were created as symlinks to `AGENTS.md`, so every harness resolves the same base file, and the gitignore whitelists both links.
- The scripts directory is whitelisted in the gitignore, and the base and README query surfaces were reworked to reference the scripts.

### Changed

- The boot load moved in two steps, both inside this release: a full dump first replaced the per-entry reads by embedding the load loop in the query surfaces, then the embedded loop was replaced wholesale by `scripts/journal-active.awk` once testing showed the inline pipeline carried the same lowercase-only slug defect.

## [0.2.0] - 2026-09-05

### Added

- The boot load redesign. Live is now defined as not closed: the load list is every journal entry whose slug no closure names. The load command ships in the base query section and the README, streaming active entry bodies in one shot.

### Changed

- Anchors are period ordering and load receipts only; they no longer declare liveness. Closures carry a verdict word (done, superseded, dropped, folded), the closing entry's text carries the resolution, and closure extraction parses the target field only, never the reason prose.
- The period end gained the stray audit and the dangling check, and grounding a report now requires a reference in the loaded record. The journal template was updated; no shapes were removed and existing journals boot identically.
- The workspace overlay file was tightened to the terser line form of the base convention.

## [0.1.1] - 2026-09-04

### Changed

- The privacy sweep. Five posture claims were stripped from the base and two from the README, leaving the deny-by-default gitignore as the single privacy explanation. The deny-by-default steps in both the adopting and syncing sections now teach the sessions whitelist as the explicit tracking opt-in.

## [0.1.0] - 2026-09-02

First versioned release of the convention. It was not written in one pass: the convention was carved out of working practice, beginning with the archive of a legacy project and a freshly scoped `AGENTS.md`, and matured across roughly a hundred pre-versioning commits before the human declared the first stable version.

### Added

- The workspace overlay contract. `AGENTS.workspace.md` replaces or appends per base section, survives every sync untouched, and wins over personal amendments. The overlay template ships the grammar, and boot reads the workspace overlay before local amendments.
- Semantic versioning, with the version line opening `AGENTS.md` and the README teaching the policy and the major-bump check against overlays.
- The deny-by-default gitignore. Everything is ignored unless whitelisted, so an incomplete ignore list can no longer leak a session, with the convention's own files as the explicit list.
- The statusless journal. Entries close by reference only, agent-chosen group threads organize topics, the knowledge flag feeds the close harvest, and findings load in full at boot. The close state chases every closer in the same breath an entry resolves, and findings link to events through references of the form path#symbol into append-only artifacts, so nothing load-bearing lives in a dynamic file.
- The artifact grammars in `templates/`, seven of them at this release: session state, plan, journal, knowledge, recipe, report, and overlay. Every grammar carries a filled sample, and the templates are the shape authority: an artifact is written by filling its grammar, never by copying another session's prose.
- The dispatch contract for subagents. Recipe and report grammars define the brief and the evidence, a lane that cannot write its report returns the artifact verbatim for the dispatcher to persist byte-clean, and a dispatch never blocks the conversation: the turn ends at launch.
- The message-first boot. The opening message names the move before anything loads, the active session is verified with one targeted grep, and new units bootstrap from the boot itself. Local amendments are read first because they may amend the boot order.
- The design loop as the default rhythm, alongside the laws that shape the work: write token-efficient, and harvest the human, meaning knowledge lands only on approval while developing ideas stay in the journal.
- The README as the repo homepage, rebuilt from an earlier team guideline and swept into coherence before the tag: its TL;DR, philosophy, journal, knowledge, boot, and close sections all match the shipped convention.
