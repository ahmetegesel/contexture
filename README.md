# contexture

contexture is an AI workspace convention that lives inside your repository so coding agents keep exact working continuity across context compactions, session resets, and harness or model switches.

- **Never repeat yourself**: Context windows compact into lossy summaries and fresh chats start cold. contexture preserves the decisions, constraints, open work, and verification proof from earlier turns so your agent picks up right where you left off, even across different harnesses or models.
- **Built for agents, zero friction for you**: You talk to your coding agent naturally in plain English while the agent drives `ctx` under the hood. You never have to memorize CLI flags or maintain notes by hand, though power users can inspect, query, or script the record anytime.
- **Pluggable by design, lightweight out of the box**: Bring your own storage drivers (driver extensions are off until the storage move is reworked, and when reworked each ships as a driver package whose install moves your record into it), workflow rhythms, command output filters, or modules under one shared convention, or start immediately with the simple zero-dependency POSIX driver shipped by default. No background servers, no API keys, no harness lock-in.

**How a session feels**

1. **Start**: Tell your agent what you want to build or fix. It checks in on your goal and opens a unit of work with its first scopes inside the repo.
2. **Build**: Think out loud, approve the plan, and iterate normally. Behind the scenes, your agent keeps notes, waits, and findings as they settle, ticks its plans, and keeps command proof current.
3. **Reset or switch**: Hit compaction, close the tab, or switch to another AI tool or model.
4. **Resume**: Open a fresh chat and say continue. Your agent reloads the unit in one step and picks up right where you left off.

## Quickstart

### With an AI agent

Paste the prompt that fits your familiarity at your repository root:

**Guided (new to contexture)**: explains what changes in plain English without showing internal plumbing, pauses once before editing files, and ends with a short orientation, tailored starter prompt, and optional Q&A tour.

> "Install contexture in this workspace by running `curl -fsSL https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.sh | sh -s -- --non-interactive`, then read `.contexture/ONBOARDING.md` and onboard this workspace in guided mode."

**Fast (already familiar with contexture)**: skips the brief and closing tour, presents a crisp plan for a single confirmation go, and ends with a brief verification receipt.

> "Install contexture in this workspace by running `curl -fsSL https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.sh | sh -s -- --non-interactive`, then read `.contexture/ONBOARDING.md` and onboard this workspace in familiar mode."

`install.sh` requires no git: it places the native `ctx` for your platform in `~/.local/bin` (or `--bin-dir`), printing a PATH hint when that folder is not on your PATH, and, given `--non-interactive`, runs `ctx init` to set up the workspace. `ctx init` preserves a pre-existing non-contexture `AGENTS.md` untouched (staging contexture's loader at `.contexture/tmp/AGENTS.loader.md`). Both paths pause once for your confirmation before changing workspace configuration and remove `.contexture/ONBOARDING.md` once adoption closes; start a fresh session afterwards so the loader boots on turn 1.

### Manual terminal install (one line)

Run in your workspace root:

```sh
curl -fsSL https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.sh | sh
# if the installer printed a PATH hint, add that folder to PATH and open a new terminal first
ctx init
```

The installer downloads the release's bare `ctx` for this platform from `releases/latest/download`, checks it against the release's `SHA256SUMS`, places it at `~/.local/bin/ctx` (or `--bin-dir=<folder>`), and prints a PATH hint. `ctx init` then previews what it will add and asks `Proceed? [Y/n]` before writing any workspace file, lists the local `.contexture/catalog/` folder's extension names (a fresh workspace has none, so it installs core and names `ctx extension search`), installs only what you select, and prints next steps at completion. Pass `--non-interactive`, `--extensions=<list>`, `--dir=<path>`, or `--dry-run` to `install.sh` and it forwards them to `ctx init` after placement; `--from=<folder>` installs from a local assets folder holding the platform's bare asset and `SHA256SUMS` (the old `--plugins` spelling is still accepted), and `--tag=<tag>` reads a pinned Release's assets instead of `releases/latest`, which is how a Windows install reads the paired `vX.Y.Z-windows` Release (the two flags refuse to run together). For the archive (manual extraction), installer flag details, or multi-repo parent workspaces, see [docs/adoption.md](docs/adoption.md).

From v0.90.0 the engine is one native binary placed once per machine, and `install.sh` downloads the release's bare `contexture-<triple>` asset for your platform from `releases/latest/download`, checking it against the release's `SHA256SUMS` before it places anything: macOS on Apple silicon (verified: the whole suite runs there before each release), macOS on Intel, Linux x86_64 and arm64 (static builds), and, on Windows, x86_64 and arm64 through `install.ps1` in PowerShell or `install.sh` under Git Bash, MSYS, or Cygwin. Each Windows asset is built by its own Windows job, which runs a release smoke on that runner before it uploads and no test of its own; the native core's vitest leg runs on the hosted Windows rows of the test workflow on a pull request, informing and never gating a release, so the file is hosted tested and unverified on a real Windows machine. The Windows tag is pushed with the main tag and waits for no rows of the tagged commit. The unix assets live in the main Release and the two Windows assets in their own Release, tagged `vX.Y.Z-windows` and paired with the main `vX.Y.Z`: a Windows install passes `-Tag vX.Y.Z-windows` in PowerShell or `--tag vX.Y.Z-windows` under Git Bash, `releases/latest` stays the unix Release, so an untagged Windows install names the tagged form and refuses, and the main Release never waits on a Windows row. The main Release also carries one archive per shipped extension (`docs-discipline.tar.gz`, `ast-doc-graph.tar.gz`, `toolchain-filters.tar.gz`), built for the same six triples, which the catalog at the tag installs by name. `--bin-dir` overrides the default `~/.local/bin`; a checksum mismatch, a platform no release ships, or a missing asset refuses before any binary is placed. `ctx init` sets up each workspace: it writes the loader, the drawer, the configuration (`record.format: 2` and the official catalog at the binary's tag), the rhythm module's data file, and the unit and rhythm declarations, the runtime anchor (one absolute link `.contexture/runtime` to the running binary, with the seven storage and data links relative to it on unix; one `runtime.exe` copy with the seven entries as hard links, or plain copies where hard links are refused, on Windows), and the onboarding text, seeds the LF block, composes the layer, and installs the extensions you choose. A fresh clone whose runtime anchor or any of the seven entries is missing or unusable runs `ctx compose` with the machine ctx on the PATH: after a successful composition it writes the anchor and seven entries from the running binary, silently, normalizing a complete seven plain-copy layout with no anchor, while `--check` writes no runtime and an existing Windows anchor is checked structurally and never upgraded. Record reads and writes need no anchor, since the core file driver is called in process; the anchor and seven entries serve the tools, moves, and hooks started through them. A drawer built before v0.90.0 is format 0 and runs `ctx migrate` to move. The archive beside the bare asset is the manual extraction artifact. On Windows, `install.ps1` is the native PowerShell installer (`irm https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.ps1 | iex`, with options through a script block), and [Git for Windows](https://gitforwindows.org) is the one prerequisite for the Git Bash form (git, Git Bash, sh, bash, gawk, sed, grep, and the core utilities). The v0.91.0 Windows asset installs on the PATH and answers `--version`, `help` and `run`, and the Windows vitest leg runs the native core's suite on the hosted rows; `ctx init` and `ctx migrate` run on Windows: `ctx init` sets up a fresh Windows workspace and `ctx migrate` moves a v0.89.0 or v0.89.1 in-drawer drawer or a v0.90.1 or v0.91.0 machine drawer. A v0.91.0 `ctx.exe` cannot set up or migrate a Windows workspace, so install this release's machine ctx first; a pre-v0.90.0 Windows drawer is set up with that release's own `install.sh` and updated through that release's Updating guide. The last shell release, v0.85.0, installs with that tag's own `install.sh` from its source tarball, which runs wherever a POSIX shell does; this installer serves the native releases, and the shell release is not supported on Windows. `ctx --version` names the version you run.

Moving or replacing the machine binary later is one re-point of the anchor: `ln -sfn "$(command -v ctx)" .contexture/runtime` on unix. On Windows it is a copy of the new binary over `.contexture\runtime.exe` and a refresh of the seven entries; with no `ctx` of that drawer running, run this from Git Bash in the workspace root:

```sh
new=$(command -v ctx.exe)
cp "$new" .contexture/runtime.exe
for f in storage/scripts/driver-resolver storage/scripts/store-data \
  storage/scripts/store-clear storage/scripts/store-move \
  storage/scripts/driver-behavior storage/drivers/posix/driver \
  modules/unit/scripts/data; do
  cp "$new" ".contexture/$f.exe"
done
```

The seven stay readable whether the copy keeps the hard links or leaves plain copies, the documented fallback. Reading and writing the record through `ctx` or the storage library needs no placed file and no anchor, since the core file driver is called in process; re-pointing matters for the tools, moves, and hooks started through the seven entries (a driver extension's tools, the storage move, `ctx migrate`'s freeze and hooks, and a hook's way back), and `ctx migrate` refuses before the plan naming the re-point when the anchor names no runnable binary. An explicit `ctx compose` repairs a missing or unusable anchor and seven entries from the running binary on either host, but it checks an existing Windows anchor structurally and never upgrades it, so replacing a binary still takes the copy and re-link step above.

### Start your first unit

Once adoption closes, prompt your AI agent:

> "Begin a new unit of work for `<your goal>`."

1. Your agent begins the unit and its first scopes, with a short plan for each.
2. You steer and review in plain prose while the agent settles findings, opens waits for what it awaits, updates what changed, and keeps verification proof in the answers.
3. When context compacts or a fresh session starts, your agent reloads the open work and continues without repeating context.

### Under the hood: what your agent runs

You do not need to memorize commands to use contexture. Your agent drives `ctx` automatically on every turn, while power users can run, inspect, or script the same commands directly anytime:

```sh
ctx help --all            # Discover core commands and every installed module's contract
ctx config load           # Assemble effective workspace configuration (read only)
ctx config schema         # Show declared configuration schemas across core and modules
ctx unit list             # List active units and each unit's derived next move
ctx unit load <unit>      # Cold-boot a fresh session onto the unit's open work
ctx unit check <unit>     # Check every record of the unit against its declaration
ctx rhythm current <unit> # Name the rhythm in force on the unit and its next gate
ctx run <command>         # Run a raw shell command through stream compaction, preserving exit code
```

Run ctx verbs directly, and run raw shell commands through `ctx run`. Run `ctx <module> help` for any module's full verb table, `ctx <module> help --usage [<verb>...]` for only its declared usage lines, or read [The engine](docs/the-engine.md) and [The record](docs/the-record.md) for complete CLI documentation.

## Updating

Upgrades stay painless because `AGENTS.md` remains a small loader that `ctx migrate`'s `record-format` step brings to the latest release (the old bytes stand in the backup's `root/` folder), team rules live in `AGENTS.workspace.md`, personal preferences live in `AGENTS.local.md`, and the record lives in the workspace's declared containers that payload updates never touch. `install.sh` places the machine `ctx` and `ctx init` sets up a fresh workspace. To update an existing workspace:

1. Check [CHANGELOG.md](CHANGELOG.md) from your installed version to the target release tag.
2. Install the new machine `ctx` (`install.sh`, or `install.ps1 -Tag vX.Y.Z-windows` on Windows, or the paired Windows Release's bare `contexture-<triple>.exe` asset and `SHA256SUMS`) and read `ctx --version`. Install it first: the new binary runs the migration, which removes the drawer's own runtime.
3. A drawer built before v0.90.0 is format 0 and a workspace at record format 1 is migration-pending; both refuse public verbs until they migrate (format 1 admits only `ctx migrate`, the extension install, update, and list verbs, the extension catalog add, update, and list verbs, the version, the help forms, and the private hook reads). From the workspace root, run `ctx migrate --dry-run` to read the plan and each step's changes; it writes nothing.
4. Run `ctx migrate` on the human's go. It backs up the runtime copies, the configuration, the loaders, the payload texts it replaces and each record it rewrites, converts the old unit files (state, tasks, entries, findings, lanes, and rhythm files) into records (keeping every old piece that fits no declared field as original text), runs each raised data format's upgrade hook under the held freeze and lands the record writes it hands back, at its `record-format` step replaces every contexture-owned root loader with this binary's loader (the old bytes stand in the backup's `root/` folder), keeps a foreign `AGENTS.md` untouched and stages the contexture loader at `.contexture/tmp/AGENTS.loader.md` as `ctx init` does, seeds this binary's own payload texts (the core law source, the builtin modules' files, the storage schema, and the onboarding text) and composes the law layer, removes the old runtime copies and documents after the switch, writes `record.format: 2`, and recomposes. An interrupted run resumes. A workspace module whose config script sources `config-lib` for `config_owner_verb` refuses until it is ported (`# config: owner`) or disabled by name.
5. To move the catalog pin, `ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>` (the version `ctx --version` names), then `ctx extension catalog update official`. Reinstall each shipped extension by name (`ctx extension install <name>`) so its line leaves the old tag; `ctx extension update` only follows a git or archive ref in place.
6. Verify with `ctx compose --check`, a boot load, `ctx unit check`, and the ground check. Where the drawer is tracked, one team commit carries the result, each teammate installs the machine ctx first, and a format-0 migration's closing lines print the scoped renormalize command for that commit; a record migration prints none. The archive is the manual extraction artifact, not the update path; the full checklist is in [docs/adoption.md#updating](docs/adoption.md#updating).

## Core model

contexture separates what stays human from what stays structured. You think, converse, and iterate freely in plain prose while the `ctx` CLI validates shapes at write time, enforces state transitions, and keeps agents decoupled from whichever storage driver backs the workspace.

### Write-time structure and subtractive liveness

Most continuity problems begin at write time through unstructured notes that drift and bloat until nothing can be trusted on reload. contexture records work in declared containers with real fields: a unit, its scopes with short plans, notes in front, waits for what it awaits, settled findings grounded by exact references, lanes as one record each, and old entries carried from earlier records. Every record keeps when it was born, when it last changed and how, and a version, and every change in place leaves a trace holding the whole piece as it stood. A change to what is true is each kind's own update, which says changed or wrong with its why and lists what refers to the changed thing. Nothing in a unit is removed: a note or a wait is let go, a finding is withdrawn, a scope is dropped, and a unit is closed with its outcome. So a fresh session boots onto the open work itself, and the declaration check (`ctx unit check`) enforces record structure mechanically.

### Convention-enforced extensibility and role separation

contexture grows without forks by composing every module, storage driver, workflow rhythm, and stream filter under one shared boot sequence, one generated law layer (`AGENTS.generated.md`), one `ctx` CLI doorway, and one pluggable storage contract (contract 6, with its reserved trace and declaration areas and its declared records). Standing repository policies live in overlays (`AGENTS.workspace.md` and `AGENTS.local.md`), repeatable workflows live as records of the rhythm module's `rhythm` container (written and edited through `ctx rhythm write`), and optional capabilities live in catalog extensions.

### Five core pillars

- **Units**: Scoped working memory for a deliverable: a unit record, scopes with short plans and their statuses, notes in front, waits for what is awaited, settled findings grounded by exact references, each change traced and each kind corrected by its own update. See [The record](docs/the-record.md).
- **Rhythms**: Workflow records with triggers, steps, and activation modes kept in the rhythm module's container, written and read through `ctx rhythm list`, `show`, `current`, `write`, and `remove`, and stamped on the unit through the `--rhythm` flag. See [Rhythms](docs/rhythms.md).
- **Subagent lanes**: One record inside its unit with its brief, report, and handed-from scope, and journal entries in its `journal` container, dispatched through `ctx unit lane delegate`, `record`, and `report` so a dispatch trace never contaminates the unit's own history. See [Units and subagents](docs/units-and-lanes.md).
- **Overlays**: Team-shared rules (`AGENTS.workspace.md`) and personal machine preferences (`AGENTS.local.md`) that amend the composed law layer without editing or forking the base convention. See [Overlays](docs/overlays.md).
- **Stream compaction (`ctx run`)**: Shell commands run through `ctx run <cmd>` (or pipe into it), collapsing verbose diffs, listings, and logs while preserving exact exit codes and full diagnostic detail on failure; binary output and anything it does not shorten pass through byte for byte. See [The engine](docs/the-engine.md).

### Human habits and non-AI teammates

Day-to-day ceremony stays slim: confirm the unit and rhythm at boot, approve plans before workspace writes, and run a handoff before resets. Teammates who never prompt an AI still benefit from explicit rules in `AGENTS.workspace.md`, recorded verification proof on pull requests, and optional documentation freshness checks.

For the full `.contexture/` drawer layout and file ownership classes, see [The engine](docs/the-engine.md#the-drawer-layout).

## Builtins and catalog extensions

### Shipped builtins

Five builtin modules work out of the box with no installation (four ship as module folders under `base/.contexture/modules/`; the `run` filter pack is carried in the binary):

- **`unit`**: Owns the unit's record containers (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, `journal`) and the 37 `ctx unit` commands over them, from `begin` and `scope begin` through `check` and `migrate --sweep`.
- **`lane`**: Keeps the quiet lane aliases (`ctx lane create`, `record`, `report`, `show`) over the lane acts `ctx unit lane delegate`, `record`, `report`, and `ctx unit get`.
- **`rhythm`**: Owns the `rhythm` container of rhythm records: lists, shows, writes, removes, and names the rhythm in force on a unit with its next gate.
- **`store`**: Declares and manages schema-checked generic data containers as declaration records through `ctx store`, and manages `storage.*` settings via `ctx store config` (the storage driver itself changes only through a driver extension's install and uninstall, and driver extensions are off until the storage move is reworked).
- **`run`**: Provides the baseline diff, directory listing, and log compaction filters for `ctx run`.

### Optional catalog extensions

Optional extensions live in `.contexture/catalog/` (with `./extensions/` as fallback) and install into `.contexture/extensions/` via `ctx extension install <name>` (and uninstall via `ctx extension uninstall <name>`, whose keep or delete answer for an extension's module data is the human's: `--keep-data` keeps it reachable for a later install, `--delete-data` removes it). Driver extensions are off until the storage move is reworked: a driver extension's install refuses up front at either record format before any file lands, `ctx migrate` and its dry run refuse in a workspace whose configured driver is a driver extension's, naming the way out (move the record back to the file driver with `ctx extension uninstall <extension>` using the ctx that installed it, before the update), and a driver extension's uninstall at record format 2 refuses before the storage moving freeze is taken, each rc 1 `ERR_INVALID_TRANSITION` with one plain line. When reworked, a driver extension's install moves the record from posix into its driver and its uninstall moves it back, the old copy backed up or deleted as the human answers (`--backup-old` or `--delete-old`). Inspect available extensions, versions, and live host readiness read-only via `ctx extension search` (every entry of the local folder, the configured catalogs, and the official; `--fetch` fetches the remote catalog lists on the human's go), `ctx extension info <name>` (cache-first; `--fetch` fetches the catalog list and tree on the same go), `ctx extension catalog` (the local folder's compatibility listing), and `ctx extension list`. A workspace configures more with `catalog.<name>: <address>` lines, and `ctx extension catalog add|remove|list|update` manages them; the official catalog is the default `ahmetegesel/contexture/extensions@v<version>`, turned off by `catalog.official: none` ([docs/adoption.md#the-module-catalog](docs/adoption.md#the-module-catalog)). Extension installation runs **only on the human's explicit go at the act** (boot never installs extensions, and the verb itself checks no go).

| Extension | Kind | What it adds | Guide |
| :--- | :--- | :--- | :--- |
| `docs-discipline` | feature | Corpus-first documentation discipline with read/write verbs, freshness checks, and a close gate (change-aware checks require `git`) | [extensions/docs-discipline/README.md](extensions/docs-discipline/README.md) |
| `ast-doc-graph` | feature | TypeScript AST and documentation graph for symbol, call-graph, rule, and pitfall queries | [extensions/ast-doc-graph/README.md](extensions/ast-doc-graph/README.md) |
| `toolchain-filters` | feature | Test runner and compiler output filters (pytest, vitest, jest, cargo test, go test) for `ctx run` | [extensions/toolchain-filters/README.md](extensions/toolchain-filters/README.md) |
| `starter-rhythms` | feature | Starter work and debug rhythms to write into your workspace's rhythm records with `ctx rhythm write` and edit there | [extensions/starter-rhythms/README.md](extensions/starter-rhythms/README.md) |
| `git` | feature | Gitignore strategy, branch and worktree mechanics, the close worktree voice, and boot ground checks as a module with its laws, one close hook line, and no verbs (explicit choice, never a default) | [extensions/git/README.md](extensions/git/README.md) |

For full catalog notes, module aliasing, and reproducing declared extensions on a fresh clone, see [docs/adoption.md#the-module-catalog](docs/adoption.md#the-module-catalog) and [docs/extensions.md](docs/extensions.md). To author your own module or extension, run `ctx extension guide` and follow the built-in `authoring` rhythm (`ctx rhythm show authoring`); the contract's depth is in [docs/modules.md](docs/modules.md) and [docs/extensions.md](docs/extensions.md).

## Docs

### Core architecture and concepts

- [The record](docs/the-record.md): Containers, fields, statuses, updates, traces, reads, and migration
- [The engine](docs/the-engine.md): Law composition, CLI dispatch, storage contract, drawer layout, and `ctx run` compaction
- [Units and subagents](docs/units-and-lanes.md): Unit lifecycles and isolated subagent lanes
- [Rhythms](docs/rhythms.md): Workflow grammar, activation modes, and the default design loop
- [Overlays](docs/overlays.md): Amendment grammar and workspace/local precedence rules

### Adoption, extensibility, and testing

- [Adoption](docs/adoption.md): Agentic onboarding, installer flags, gitignore topologies, and upgrading
- [Modules](docs/modules.md): Standard module folder, manifests, laws, verbs, hooks, and stream filters
- [Extensions](docs/extensions.md): Extension manifests, feature and storage-driver kinds, installation, and extension tests
- [Tests](tests/README.md): Upstream vitest test suite running the shipped product as child processes

## Maintaining contexture

This repository builds the convention; the shippable core is tracked under `base/` and catalog extensions under `extensions/`, while the live root (`AGENTS.md`, `.contexture/`) and the agent-facing corpus stay untracked working state. Edit `base/` and `extensions/` directly, run targeted tests from `tests/` (`bun run test:changed` or `bun run test:<project>`, plus `bun run test:prerelease` (the harness suite, the base format check and cargo, the extension crates, the logged fast and heavy sets, and the rule coverage report, with no full vitest run after them) and extension manifest version bumps before tagging; see [tests/README.md](tests/README.md) and [docs/extensions.md](docs/extensions.md)), and apply `base/` class-aware onto your live drawer following [docs/adoption.md#payload-classes-and-syncing](docs/adoption.md#payload-classes-and-syncing). The engine and the storage core are one native binary built from `base/crates/` (Rust stable, the standard library alone except the one target-gated `windows-sys` dependency on Windows, and no build dependency): a checkout holds it only after `bun run build:native` from `tests/` builds it and places it in `base/`, which the suite's global setup also does before any test, so build first before anything runs from `base/`. The tags start the release workflow (`.github/workflows/release.yml`), which only releases: it builds each platform's program, starts each built program once in the machine smoke, and publishes the main Release's 12 files on the `vX.Y.Z` tag and the paired five-file Windows Release on the `vX.Y.Z-windows` tag pushed with it, each with its archives, bare `contexture-<triple>` assets, and `SHA256SUMS`, waiting for no rows of the tagged commit; `bun run release:archive <triple> <binary> <out>` from `tests/` assembles one archive the same way locally. The hosted test workflow (`.github/workflows/test.yml`) starts on a pull request alone: on Linux alone it runs `cargo clippy`, `cargo test`, builds ctx and runs every vitest project (the hosted macOS row is dropped; macOS on ARM is verified on this Mac alone), and on Windows its four rows run the native core's 14 projects, with `cargo clippy`, the locked release build, `cargo test`, the bare asset with its `SHA256SUMS`, and the PowerShell installer once per triple on shard two; it informs and never gates a release.
