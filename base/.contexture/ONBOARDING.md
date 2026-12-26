# contexture agentic onboarding guideline

@purpose
  instructions for an agent onboarding contexture into any workspace (greenfield or existing, with or without git).

@modes
  guided (default): active unless the human's prompt specifies familiar mode; never waste a turn asking which mode to use. Speaks in plain English about only what affects the human and their repository (files touched or preserved, real habit conflicts, and plain-word extension recommendations with host readiness). Hides internal `ctx` CLI commands, `.contexture/tmp/` paths, `@append`/`@replace` mechanics, unit and scope slugs, and raw `@proposal` grammar from chat while driving `ctx` record verbs internally. Uses ONE confirmation pause (`@propose`) before workspace writes, and closes (`@close`) with a 10 to 15 line plain-English orientation plus an optional Q&A or tour offer.
  familiar: active when the human's prompt requests familiar or fast mode. Skips the introductory brief, conceptual explanations, closing orientation guide, and Q&A tour offer completely. Presents a crisp structured plan summary for a single confirmation go (`@propose`), and closes (`@close`) with a terse 3-line verification receipt.

@windows
  the native ctx ships for Windows x86_64 and arm64 as a bare asset and a per platform archive in its own Release, tagged vX.Y.Z-windows and paired with the main vX.Y.Z: releases/latest stays the unix Release, so a Windows install passes -Tag vX.Y.Z-windows to install.ps1 under PowerShell or --tag vX.Y.Z-windows to install.sh under Git Bash; Git for Windows is the one prerequisite for the Git Bash form (git, Git Bash, sh, bash, gawk, sed, grep, and the core utilities), and every entry carries .exe, ctx.exe first. The main Release also carries docs-discipline, ast-doc-graph and toolchain-filters as per-tag archives over the same six triples, and their prebuilt Windows binaries install, though their own Windows rows are unproven on a real machine. This release runs ctx init and ctx migrate on Windows: a fresh workspace is set up in PowerShell or Git Bash by ctx init, its runtime anchored as one runtime.exe copy with the seven storage and data entries as hard links (plain copies on a volume without hard links), and a v0.89.0 or v0.89.1 in-drawer drawer or a v0.90.1 or v0.91.0 machine drawer moves by ctx migrate; a v0.91.0 ctx.exe cannot set up or migrate a Windows workspace, so update to this release first. A catalog, git, or archive extension source and the per machine cache are outside this release's Windows proof. The shell release v0.85.0 is not supported on Windows. Limits a user meets: antivirus or OneDrive sharing holds can refuse a rename past the two second retry (never a torn file), Smart App Control can block an unsigned ctx.exe, a running ctx.exe cannot be replaced while it runs, and a CRLF checkout of a shell extension's script reaches sh with a trailing CR on every line, so its compound statements can fail though its #! line resolves.

@phases
  the adoption unit begins at phase 1 and the record grows as work happens: notes, waits, findings, scopes, and outcomes carry the whole history, proposals and verdicts included
  1. ISOLATE: verify `ctx` on the PATH first, create a dedicated branch when inside a git repository (never onboard on main), verify starting state, begin `adopt-contexture` with its objective, and record the active mode (`guided` or `familiar`)
  2. ASSESS: inventory topology, instruction surfaces, harnesses, and live catalog extensions; derive the installation plan
  3. PROPOSE: present the derived plan with a single confirmation pause per active mode (`guided` or `familiar`); the human confirms, amends, or discusses; no workspace configuration write before the verdict
  4. EXECUTE: configure, migrate, install confirmed extensions, swap the staged loader if preserved, and symlink strictly per the confirmed plan, running the default rhythm; drift halts and re-confirms
  5. VERIFY: run verification queries against the live record (plus `ctx docs gate` when `docs-discipline` is installed in git and its corpus holds a doc), clean up ephemeral adoption files, close `adopt-contexture` with its outcome, and deliver the mode closing (`guided` orientation plus optional Q&A offer, or `familiar` terse receipt) before starting a fresh session

@isolate
  1. startup check, first and short: confirm `ctx` runs (`ctx --version`; `ctx.exe` on Windows; `@windows` has the platform's install and limits); once the binary is verified (and `AGENTS.generated.md` is read), raw shell commands run through `ctx run` (`ctx.exe run` on Windows) for stream compaction, while ctx verbs run directly, never through the runner (`@laws#compact-streams`)
  2. check git availability (`ctx run git rev-parse --is-inside-work-tree 2>/dev/null`): when not inside a git repository, note non-git workspace, skip branch steps, and begin the unit directly
  3. when inside a git repository: inspect `ctx run git status -s`, distinguishing pre-staged adoption files (`.contexture/`, `AGENTS.md`, `AGENTS.generated.md`, `extensions/`) from unrelated uncommitted project changes; halt only if unrelated dirty project files exist
  4. branch (git workspaces): `ctx run git checkout -b adopt-contexture` (or team branch convention; carries untracked pre-staged adoption files onto the new branch cleanly); never execute onboarding directly on main/master/production branches
  5. begin the adoption unit: `ctx unit begin adopt-contexture --objective="onboard contexture into this workspace"`; the answer names the begun unit and the next step, begin a scope
  6. record the starting state as a note (`ctx unit note add adopt-contexture --what="..."`): the active mode (`guided` or `familiar`), the branch or non-git posture, whether a pre-existing `AGENTS.md` was preserved with contexture's loader staged at `.contexture/tmp/AGENTS.loader.md`, and the starting state
  7. a fresh workspace is at record format 2; a drawer at record format 1 admits only `ctx migrate`, the extension commands `install`, `update`, and `list`, `--version`, every help form, and the private hook reads, so when the workspace stands at format 1, run `ctx migrate --dry-run` and then `ctx migrate` on the human's go before any record work

@assess
  topology:
    standalone repo: contains application code (src/, package.json, Cargo.toml, pyproject.toml, etc.)
    parent workspace: contains multiple independent repositories as subdirectories
  git: the git extension is a choice with no default, and the docs module's git dependency is a fact: its change-aware verbs, the check, the gate, and the drift read git's delta under every driver, and a workspace without git keeps the audit, the query, and the writes and loses the change-aware checks
  instruction stack first: check whether `.contexture/tmp/AGENTS.loader.md` exists (by listing `.contexture/tmp`) before reading it so no speculative read fails when no pre-existing `AGENTS.md` was preserved; read the existing `AGENTS.md` (the untouched root `AGENTS.md` when preserved) and its derivations (`CLAUDE.md`, `GEMINI.md`, harness files) first and whole, since they name the rules that matter and often where the rest live
  know the convention whole: ONBOARDING is the procedure, not the convention: run `ctx compose`, read the contexture loader (`AGENTS.md`, or `.contexture/tmp/AGENTS.loader.md` when root `AGENTS.md` was preserved), read `AGENTS.generated.md` at the root whole, and read the upstream README from the URL in `@update` (via web, `ctx run curl`, or git if present; if offline, map from `AGENTS.generated.md` and note that upstream README was unreachable)
  discover live catalog extensions: run read-only `ctx extension search`, `ctx extension list`, and `ctx extension info <name>` for candidate extensions to inspect available extensions, what `ctx init` may already have installed, and live host readiness probe results; the bare `ctx extension catalog` lists the local folder's names; in `guided` mode, translate findings into plain-English value and readiness lines instead of raw probe dumps
  map from the destination: walk the convention's sections one by one against the workspace's material: for each capability, what feeds it, what conflicts with it, what belongs there; migration follows the destination, never the file list
  governance: map every rule surface against the incoming convention; each contradicts, overlaps, or complements it, and the plan must resolve each one; the stack guides the sweep, the sweep covers what the stack misses (contributing guides, style and lint configs, CI rules, documentation conventions)
  reading budget: rule-bearing surfaces read whole, they are small and dense; structure is derived by listing, never by reading; application code is out of scope
  ask freely: derive what evidence answers, and ask the human what only they know: resolutions, history, intent; a wrong assumption costs more than a question

@modules
  the module catalog: the builtins ship with the base and need no install; the extensions install through `ctx extension install <name>` on the human's go at the act; the human chooses the extensions, and the agent reads the installed surfaces through `ctx help --all`; discover available extensions and host readiness through `ctx extension search` (every local, configured, and official catalog entry; `--fetch` fetches the remote lists into the per machine cache on the human's go) and `ctx extension info <name>` (cache-first; `--fetch` fetches the list and tree on the same go), while the bare `ctx extension catalog` lists the local `.contexture/catalog/` folder, which is also `ctx init`'s interactive menu source (a fresh workspace has none, so init installs core and names `ctx extension search`).
  builtin unit: the record's containers and their commands: the unit and its scopes, plans, notes, waits, and findings across compaction and harness change, with `ctx unit` begin, close, reopen, update, scope, plan, note, wait, finding, lane, load, get, history, refers, events, search, check, list, diagnose, and migrate; no install.
  builtin run: the base filter pack: diff, directory listing, and log filters selected by command identity or stream signature, so command output compacts through `ctx run`; filter-only, so it stays silent in `ctx help`; no install.
  builtin lane: the subagent dispatch surface through `ctx unit lane`: delegate, record, and report, each lane one record inside its unit with its brief, report, handed_from, and journal entries; no install.
  builtin rhythm: the process surface over rhythm records: `ctx rhythm` lists the rhythms with their triggers and activations, shows one whole, names the rhythm in force with its next gate, and writes or removes the workspace's own copy; no install.
  builtin store: the free container module: `ctx store` declares a container as a declaration record in the store namespace's `_decl` area (the old `containers/<name>` address kept as an alias), with a one-line description, a minting, and field lines and keeps its records through get, list, put, set, delete, check, search, and config, each write checked against the declaration; no install.
  extension docs-discipline: the corpus-first documentation discipline: the docs module's read verbs (query, get, search, audit, check, gate, nudge), its schema-checked write verbs, and its close gate over a typed-block corpus; install it when agents should consult a corpus before code; its change-aware checks need git.
  extension ast-doc-graph: the AST and documentation graph: index the workspace's TypeScript code and documentation corpus into one queryable graph, then query symbols, call graphs, rules, and pitfalls; install it when the workspace holds TypeScript sources or a corpus to link.
  extension toolchain-filters: the toolchain filter pack: pytest, vitest and jest, cargo test, go test, and compiler error filters for `ctx run`; install it when the workspace runs those toolchains, and adopt only the filters its streams match.
  extension starter-rhythms: the starter work and debug rhythms, to copy into the workspace's own rhythm records through `ctx rhythm write` and edit; install it when no team rhythm emerged from the instruction stack.
  extension git: the git management discipline: the gitignore strategy, the branch and worktree mechanics, and the boot ground check, as a module with its laws and no verbs; a choice with no default, install it when the workspace is a git repository and wants those mechanics; the docs-discipline change-aware checks need git the tool either way.
  authoring: to add an extension, run `ctx extension guide` and follow the builtin `authoring` rhythm (`ctx rhythm show authoring`): settle what it is and its language, agree the declarations, start from `ctx extension new`, build, check, try in a scratch workspace, then install on the human's go and settle; the repository's docs/modules.md and docs/extensions.md carry the depth.

@propose
  the flow collapses into ONE confirmation pause before any workspace configuration write or extension install; every verdict lands in the adoption record
  1. write the internal working `@proposal` draft to `.contexture/tmp/proposal.md` (never paste raw `@proposal` grammar to the human in `guided` mode), and open a wait on `adopt-contexture` awaiting the human's confirmation: `ctx unit wait on adopt-contexture --on=human --for="confirmation of the plan" --about=none`
  2. ephemeral files guard: `.contexture/tmp/proposal.md` and `.contexture/ONBOARDING.md` are ephemeral adoption files deleted at close, so never bind permanent `--ref` targets on notes, scopes, or findings to them; record settled summaries directly as notes and findings
  3. legacy turn-end pause: legacy turn-end workspace file rules (status files, session notes, changelogs) pause until the confirmation verdict: before that verdict, onboarding progress lives only in `.contexture/tmp/proposal.md` and the adoption unit record
  4. single confirmation pause (by active mode): actually invoke the harness question tool (using multi-select for independent choices such as candidate extensions and symlinks, never grouping compatible extensions into a single radio choice) or, if no question tool exists, end the chat message with explicit choices and a direct go/confirm ask; never end the turn on passive summary text or parenthetical notes without a question-tool call or explicit confirmation prompt; include any discovered multi-step workflows or checklists (proposed as rhythm records to write through `ctx rhythm write` once confirmed, per `@rhythms#placement`, never `@append @laws`) and any real rule conflicts with base `@laws` in the choices so the human settles each one:
     - in `guided` mode: present ONE plain-English message containing (a) a 2 to 3 sentence brief of what contexture brings to this workspace, (b) what files are added or changed vs preserved, (c) any real habit conflicts discovered, (d) plain-word extension recommendations and host readiness, and (e) any open questions beside the choices they affect; keep internal `ctx` CLI commands, `.contexture/tmp/` paths, `@append`/`@replace` mechanics, and record slugs out of chat; end the turn with the active question tool or explicit confirmation ask
     - in `familiar` mode: skip the brief and present a crisp plan summary (topology, files touched or preserved, candidate extensions, rhythms, gitignore, symlinks, open questions) paired with the question tool or an explicit go/choice ask at the end of the message
  5. once confirmed, update `.contexture/tmp/proposal.md` if answers refined any detail and record the verdict on `adopt-contexture`: `ctx unit wait arrived adopt-contexture <wait> --what="..."` closes the confirmation wait with the verdict (or lands a finding it settles in the same command, joined by `+`); write the settled summary as notes and any durable decision as a finding (`ctx unit finding settle`); no workspace write before confirmation, and never widen exceptions beyond what the human confirmed; an approval ask for an unseen or stale plan is never valid

@proposal
  @brief
    <what contexture is, what it promises, what it tries to solve, what it provides, and what this workspace gains against its current setup, written for a human who knows nothing about the repo, grounded in the assessment's findings>
  @assessment
    topology: <standalone | parent workspace>, <the evidence>
    instruction stack: <the files read whole>
    rule surfaces: <every surface found, one per line; each contradicts, overlaps, or complements the convention>
  @plan
    staging: <already staged by ctx init (version, the official catalog pin at the binary's tag, and whether existing AGENTS.md was preserved with loader at .contexture/tmp/AGENTS.loader.md), or manual staging source>
    extensions: <catalog extensions to install on human go, grounded in ctx extension search and the local catalog's probes; none states none>
    overlay: <AGENTS.workspace.md @append blocks, which existing rules migrate where; none states none>
    local: <AGENTS.local.md preferences; none states none>
    rhythms: <work patterns found in the stack: each becomes a rhythm record proposed through ctx rhythm write; none states none>
    units: <existing units, under the record root or the deprecated sessions root: adopted, archived, or left; none states none>
    symlinks: <harness entry points to wire; none states none>
    gitignore: <the strategy per topology>
    git: <the git extension: install it or leave it out; no default; the docs-discipline module's change-aware checks need git>
    deletions: <existing rules superseded by the convention; none states none>
    untouched: <what deliberately stays outside contexture>
  @questions
    <every open question beside the plan: resolutions, history, intent the evidence cannot answer; none states none>

@configure
  strictly per the confirmed plan; drift halts and re-confirms; run the default rhythm: the confirmed work lands as scopes begun with `ctx unit scope begin` (its objective, criteria, plan lines, and references); the move is the innermost scope in hand, which `ctx unit list` prints as the unit's next move, and a waiting scope turns in hand with `ctx unit scope turn-to` or when work lands in it; a scope parked for a while goes back to waiting with `ctx unit scope park`; drift updates the scope in the same breath through `ctx unit scope update` with changed or wrong and its why; a scope concludes with `ctx unit scope conclude --outcome="..." --met="..."` and its plan lines are ticked with `ctx unit plan tick`. Decisions, reversals, constraints, and waits land as they surface: notes with `ctx unit note add`, waits with `ctx unit wait on` and `ctx unit wait arrived` or `ctx unit wait let-go`, findings with `ctx unit finding settle`, `ctx unit finding replace`, or `ctx unit finding withdraw`; each kind also has its own update when what stands must be corrected
  base assets:
    verify the machine ctx: follow the installer's PATH hint first when it printed one, then confirm `ctx --version` (`ctx.exe --version` on Windows) answers the version the installer placed, and that the workspace holds `AGENTS.md` and `.contexture/` with no `Cargo.toml`, `Cargo.lock`, or `crates/` of the upstream `base/` applied; the drawer carries no engine entry, and its runtime is the one absolute link `.contexture/runtime` with its seven storage and data paths as links relative to it on unix, or one `runtime.exe` copy with the seven entries as hard links (plain copies on a volume without hard links) on Windows; a fresh clone missing the runtime anchor or any entry is repaired by `ctx compose` with the machine ctx on the PATH, while an existing Windows anchor is checked structurally and not upgraded; a manual staging source follows the release's archive and `SHA256SUMS`; a fresh workspace is at record format 2, and a drawer at record format 1 is moved by `ctx migrate` (dry run first, then the run on the human's go)
    install recovery: a failed `ctx init` leaves no half-installed workspace, so a rerun with a good source finishes it; the fresh-workspace guard refuses inside an enclosing drawer, and a shell era drawer is pointed at `ctx migrate`
    compose the law layer: `ctx compose`; it builds `AGENTS.generated.md` at the root from the core source and the installed modules, and the loader verifies or recomposes it at every boot; after a successful composition it also repairs a missing or unusable runtime anchor and seven placed entries from the running binary, silently, while an existing Windows anchor is checked structurally and not upgraded
    install newly confirmed extensions on the human's go: check `ctx extension list` for any already installed during `ctx init`, then run `ctx extension install <name>` for each remaining confirmed extension (`git` lands `@git` and its boot ground clause); a confirmed driver extension (a third party one: the catalog ships none) installs first, before any extension that seeds data (the installer writes each extension's declaration and rhythm records; docs-discipline writes its declaration records at install and no corpus doc), so its move finds posix empty and needs no old copy answer; otherwise the installer asks whether to back up or delete the posix copy, and the agent relays that question to the human and passes the answer as `--backup-old` or `--delete-old`, never defaulting it; each install writes its `extension.<name>:` line into the workspace configuration, the declaration a fresh clone reinstalls from with one bare `ctx extension install` on the human's go, which skips driver extensions, each installed by name on the human's go since its install moves the record (boot never installs from it)
    workspace configuration: inspect effective settings and declared module schemas with `ctx config load` and `ctx config schema`, and apply confirmed settings strictly through their owner config verbs (`ctx store config`, `ctx search config`); the storage driver is no setting: a driver extension's install sets it, and a driver's settings (its location among them) are given at that install as `--driver-config=<key>=<value>`, the keys its own config schema declares; never edit workspace configuration by hand
    loader swap: when `ctx init` preserved a pre-existing `AGENTS.md`, move `.contexture/tmp/AGENTS.loader.md` to `AGENTS.md` only after migrating the existing rules into `AGENTS.workspace.md`
  gitignore:
    standalone repo:
      never deny by default (*); do not alter project file tracking
      append personal amendments to existing .gitignore (AGENTS.local.md)
      per confirmed plan: ignore or track .contexture/units/ (and the deprecated .contexture/sessions/ while units remain in it) and .contexture/rhythms/ based on team choice
      always ignore the composed law layer with the root-anchored line /AGENTS.generated.md (built at install and boot, never tracked, never edited); a repository that ignored it at its old place replaces its .contexture/laws/AGENTS.generated.md ignore line with /AGENTS.generated.md once the update compose has removed the legacy file (update step 9, before the step 10 review)
      always ignore the scratch drawer with the line .contexture/tmp/, where the engine stages its own scratch at every call (update step 9)
      track .contexture/config (its extension lines declare the installs a clone reproduces) and .contexture/catalog/ (the workspace catalog copy) unless the team explicitly chooses not to vendor the catalog
      when docs-discipline is installed under posix, ignore .contexture/docs/ (the agent-facing corpus, which posix keeps in the drawer as untracked working state by default, while docs/*.md guides stay tracked); a team that chooses to commit its corpus leaves the line out, a choice that turns a later storage driver install into a team decision
      when a storage driver extension is installed, ignore the storage its driver keeps, the lines the extension README's git ignore step names: a driver's own storage is never tracked; where the team tracks its record or module data, a driver install is a team decision, since its move leaves those posix files deleted in git's view and each teammate installs the extension by name
    parent workspace:
      deny-by-default (*) allowed only if repo tracks contexture configuration alone
      whitelist shared files explicitly:
        !.gitignore
        !.gitattributes
        !AGENTS.md
        !AGENTS.workspace.md
        !README.md
        !.contexture/
        !.contexture/**
        (and active harness symlinks: !CLAUDE.md, !GEMINI.md)
      re-ignore the scratch drawer after the whitelist: the line .contexture/tmp/ follows !.contexture/**, which otherwise re-includes it, the later line winning (update step 9)
      the catalog at .contexture/catalog/ rides automatically under !.contexture/**
      the generated law layer AGENTS.generated.md sits at the root under the deny-by-default (*), so it stays ignored with no line of its own: whitelist the AGENTS files by name, never with an AGENTS*.md glob, which would track it; a workspace that re-ignored it at its old place drops its .contexture/laws/AGENTS.generated.md re-ignore line once the update compose has removed the legacy file (update step 9, before the step 10 review)
      when docs-discipline is installed under posix, re-ignore the agent-facing corpus beside the scratch drawer: the line .contexture/docs/ follows !.contexture/**, which otherwise re-includes it (the corpus is untracked working state by default, unless the team chooses to commit it), while whitelisting any docs/*.md guides
      when a storage driver extension is installed, re-ignore its database file and its -wal and -shm side files beside the scratch drawer: the lines the extension README's git ignore step names follow !.contexture/**, which otherwise re-includes them; the record rides !.contexture/** here, so a driver install is a team decision (git sees the posix record deleted, and each teammate installs the extension by name)
  migration:
    if existing AGENTS.md, CLAUDE.md, or other instruction files exist:
      extract discovered multi-step workflows and checklists into rhythm records through `ctx rhythm write <name> < file` once the plan is confirmed, per `@rhythms#placement` (`use when:` trigger and numbered `N. GATE: outcome` steps), never placing workflows or checklists in `@append @laws`
      extract project-specific invariants (architecture, test/build commands, code style) into `AGENTS.workspace.md` under appropriate `@append` blocks (`@append @laws`, `@append @layout`, `@append @interact`)
      resolve conflicts with base `@laws` cleanly per the confirmed plan: never append rules that contradict base `@laws` (such as `@laws#compact-streams`) or widen exceptions beyond what the human confirmed
    initialize AGENTS.workspace.md with workspace versioning rules
    initialize AGENTS.local.md with local preferences (plain hyphens, etc.)

@symlink
  strictly per the confirmed plan
  wire harness entry points to AGENTS.md (the loader):
    for each existing harness file identified during assessment, or active harnesses in use (e.g. CLAUDE.md, GEMINI.md):
      replace or point entry file with symlink: `ctx run ln -s AGENTS.md <harness-file>`
    propose symlinks to human for any detected agent environments
  if filesystem or OS forbids symlinks: duplicate AGENTS.md or reference it

@verify
  never create a self-referential verify-and-close scope (verification and closing run here and in `@close`, not as a scope)
  1. conclude every execution scope (`ctx unit scope conclude --outcome="..." --met="..."` where criteria stand), settle durable findings (`ctx unit finding settle`), let go or digest notes, arrive or let go every wait, and record the closing note on `adopt-contexture` FIRST (with settled prose, never `--ref` to ephemeral onboarding files), strictly before running `ctx unit load` and `ctx unit check`
  2. verify the law layer and workspace configuration: `ctx compose --check` (which writes no layer and no runtime), run `ctx config load` to confirm effective workspace configuration, and confirm root `AGENTS.md` is now the contexture loader with no leftover `.contexture/tmp/AGENTS.loader.md`
  3. run boot load and check: `ctx unit load adopt-contexture` (read every page the map reports) and `ctx unit check adopt-contexture` (must exit 0); make zero record writes (no scopes, notes, waits, or findings) after that `ctx unit load` (if any check flags a gap, fix it and re-run `ctx unit load` and `ctx unit check`)
  4. when `docs-discipline` is installed inside a git repository, run `ctx docs gate` once its corpus holds a doc: a fresh install writes no corpus doc (the docs discipline rides the docs module's laws and rhythms), and over an empty corpus the gate, like `ctx docs query --index`, refuses rc 1 naming the empty corpus; when the adoption wrote no doc, skip the gate and leave the first doc to the `docs-authoring` rhythm
  5. before `ctx unit close adopt-contexture --outcome="..."`, run `ctx run git status` and `ctx run git diff` when in a git repository (else summarize changed files) and review them alongside the adoption record with the human

@close
  1. once `@verify` passes on the final record, close `adopt-contexture` with its outcome: `ctx unit close adopt-contexture --outcome="<what the adoption delivered>"`; close refuses while open scopes or open waits about no scope stand, so let each arrive or let it go and conclude or drop each scope first
  2. delete `.contexture/ONBOARDING.md`, `.contexture/tmp/proposal.md`, and any leftover `.contexture/tmp/AGENTS.loader.md` (plus any `ONBOARDING.md` gitignore whitelist line), keeping `.contexture/catalog/`
  3. deliver the mode closing:
     - `guided`: a 10 to 15 line plain-English orientation covering what changes in the next chat, 3 tiny habits (start named work, confirm before edits, handoff or close before wrapping up), 1 plain line per installed add-on (or a core-only note), and 1 workspace-tailored starter prompt for the next chat, plus an optional Q&A or quick tour offer before starting a fresh agent session on the new `AGENTS.md` loader from turn 1
     - `familiar`: a terse 3-line verification receipt (summary of applied changes and installed extensions, compose plus check status, and reminder to start a fresh session on the new `AGENTS.md` loader from turn 1) with zero orientation or tour offer
