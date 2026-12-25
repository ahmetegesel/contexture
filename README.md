# contexture

contexture is an AI workspace convention that lives inside your repository so coding agents keep exact working continuity across context compactions, session resets, and harness or model switches.

- **Never repeat yourself**: Context windows compact into lossy summaries and fresh chats start cold. contexture preserves the decisions, constraints, open work, and verification proof from earlier turns so your agent picks up right where you left off, even across different harnesses or models.
- **Built for agents, zero friction for you**: You talk to your coding agent naturally in plain English while the agent drives `ctx` under the hood. You never have to memorize CLI flags or maintain notes by hand, though power users can inspect, query, or script the record anytime.
- **Pluggable by design, lightweight out of the box**: Bring your own storage drivers (each shipped as a driver package whose install moves your record into it), workflow rhythms, command output filters, or modules under one shared convention, or start immediately with the simple zero-dependency POSIX driver shipped by default. No background servers, no API keys, no harness lock-in.

**How a session feels**

1. **Start**: Tell your agent what you want to build or fix. It checks in on your goal and opens a dedicated work track inside the repo.
2. **Build**: Think out loud, approve the plan, and iterate normally. Behind the scenes, your agent tracks open work, logs decisions, and keeps command proof current.
3. **Reset or switch**: Hit compaction, close the tab, or switch to another AI tool or model.
4. **Resume**: Open a fresh chat and say continue. Your agent reloads the live state in one step and picks up right where you left off.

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

From v0.90.0 the engine is one native binary placed once per machine, and `install.sh` downloads the release's bare `contexture-<triple>` asset for your platform from `releases/latest/download`, checking it against the release's `SHA256SUMS` before it places anything: macOS on Apple silicon (verified: the whole suite runs there before each release), macOS on Intel, Linux x86_64 and arm64 (static builds), and, on Windows, x86_64 and arm64 through `install.ps1` in PowerShell or `install.sh` under Git Bash, MSYS, or Cygwin. Each Windows asset is built by its own Windows job, which runs `cargo test` and a smoke on that runner before it uploads; the native core's vitest leg runs on the hosted Windows rows of the test workflow, informing and never gating the upload, so the file is hosted tested and unverified on a real Windows machine. The unix assets live in the main Release and the two Windows assets in their own Release, tagged `vX.Y.Z-windows` and paired with the main `vX.Y.Z`: a Windows install passes `-Tag vX.Y.Z-windows` in PowerShell or `--tag vX.Y.Z-windows` under Git Bash, `releases/latest` stays the unix Release, so an untagged Windows install names the tagged form and refuses, and the main Release never waits on a Windows row. The main Release also carries one archive per shipped extension (`docs-discipline.tar.gz`, `ast-doc-graph.tar.gz`, `toolchain-filters.tar.gz`), built for the same six triples, which the catalog at the tag installs by name. `--bin-dir` overrides the default `~/.local/bin`; a checksum mismatch, a platform no release ships, or a missing asset refuses before any binary is placed. `ctx init` sets up each workspace: it writes the loader, the drawer, the configuration (`record.format: 1` and the official catalog at the binary's tag), the runtime anchor (one absolute link `.contexture/runtime` to the running binary, with the seven storage and data links relative to it on unix; one `runtime.exe` copy with the seven entries as hard links, or plain copies where hard links are refused, on Windows), and the onboarding text, seeds the LF block, composes the layer, and installs the extensions you choose. A fresh clone whose runtime anchor or any of the seven entries is missing or unusable runs `ctx compose` with the machine ctx on the PATH: after a successful composition it writes the anchor and seven entries from the running binary, silently, normalizing a complete seven plain-copy layout with no anchor, while `--check` writes no runtime and an existing Windows anchor is checked structurally and never upgraded. A drawer built before v0.90.0 is format 0 and runs `ctx migrate` to move. The archive beside the bare asset is the manual extraction artifact. On Windows, `install.ps1` is the native PowerShell installer (`irm https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.ps1 | iex`, with options through a script block), and [Git for Windows](https://gitforwindows.org) is the one prerequisite for the Git Bash form (git, Git Bash, sh, bash, gawk, sed, grep, and the core utilities). The v0.91.0 Windows asset installs on the PATH and answers `--version`, `help` and `run`, and the Windows vitest leg runs the native core's suite on the hosted rows; `ctx init` and `ctx migrate` run on Windows: `ctx init` sets up a fresh Windows workspace and `ctx migrate` moves a v0.89.0 or v0.89.1 in-drawer drawer or a v0.90.1 or v0.91.0 machine drawer. A v0.91.0 `ctx.exe` cannot set up or migrate a Windows workspace, so install this release's machine ctx first; a pre-v0.90.0 Windows drawer is set up with that release's own `install.sh` and updated through that release's Updating guide. The last shell release, v0.85.0, installs with that tag's own `install.sh` from its source tarball, which runs wherever a POSIX shell does; this installer serves the native releases, and the shell release is not supported on Windows. `ctx --version` names the version you run.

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

The seven stay readable whether the copy keeps the hard links or leaves plain copies, the documented fallback. An explicit `ctx compose` repairs a missing or unusable anchor and seven entries from the running binary on either host, but it checks an existing Windows anchor structurally and never upgrades it, so replacing a binary still takes the copy and re-link step above.

### Start your first unit

Once adoption closes, prompt your AI agent:

> "Bootstrap a new unit of work to `<your goal>`."

1. Your agent opens a scoped work track for your goal and prepares the initial plan.
2. You steer and review in plain prose while the agent tracks open tasks, records decisions, and logs verification proof.
3. When context compacts or a fresh session starts, your agent reloads the live unclosed record and continues without repeating context.

### Under the hood: what your agent runs

You do not need to memorize commands to use contexture. Your agent drives `ctx` automatically on every turn, while power users can run, inspect, or script the same commands directly anytime:

```sh
ctx help --all            # Discover core commands and every installed module's contract
ctx config load           # Assemble effective workspace configuration (read only)
ctx config schema         # Show declared configuration schemas across core and modules
ctx unit list             # List active units and each unit's derived next task
ctx unit load <unit>      # Cold-boot a fresh session onto the unit's live working record
ctx run <command>         # Run a shell command through stream compaction, preserving exit code
```

Run `ctx <module> help` for any module's full verb table, `ctx <module> help --usage [<verb>...]` for only its declared usage lines, or read [The engine](docs/the-engine.md) and [The record](docs/the-record.md) for complete CLI documentation.

## Updating

Upgrades stay painless because `AGENTS.md` remains a small untouched loader, team rules live in `AGENTS.workspace.md`, personal preferences live in `AGENTS.local.md`, and unit records live in workspace-owned folders that payload updates never touch. `install.sh` places the machine `ctx` and `ctx init` sets up a fresh workspace. To update an existing workspace:

1. Check [CHANGELOG.md](CHANGELOG.md) from your installed version to the target release tag.
2. Install the new machine `ctx` (`install.sh`, or `install.ps1 -Tag vX.Y.Z-windows` on Windows, or the paired Windows Release's bare `contexture-<triple>.exe` asset and `SHA256SUMS`) and read `ctx --version`. Install it first: the new binary runs the migration, which removes the drawer's own runtime.
3. A drawer built before v0.90.0 is format 0 and refuses every public verb until it migrates. From the workspace root, run `ctx migrate --dry-run` to read the plan and each step's changes; it writes nothing.
4. Run `ctx migrate` on the human's go. It backs up the runtime copies, the configuration, the loaders and each artifact it rewrites, removes the runtime copies, rewrites the extension lines, reinstalls the installed extensions from their sources with their data kept, points the loader at `ctx compose`, seeds the LF block, writes `record.format`, and recomposes. An interrupted run resumes. A workspace module whose config script sources `config-lib` for `config_owner_verb` refuses until it is ported (`# config: owner`) or disabled by name; a module whose data format rises runs its upgrade hook after the backup.
5. To move the catalog pin, `ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>` (the version `ctx --version` names), then `ctx extension catalog update official`. Reinstall each shipped extension by name (`ctx extension install <name>`) so its line leaves the old tag; `ctx extension update` only follows a git or archive ref in place.
6. Verify with `ctx compose --check`, a boot load, `ctx unit audit`, and the ground check. Where the drawer is tracked, one team commit carries the result, each teammate installs the machine ctx first, and the migration's closing lines print the scoped renormalize command for that commit. The archive is the manual extraction artifact, not the update path; the full checklist is in [docs/adoption.md#updating](docs/adoption.md#updating).

## Core model

contexture separates what stays human from what stays structured. You think, converse, and iterate freely in plain prose while the `ctx` CLI validates shapes at write time, enforces state transitions, and keeps agents decoupled from whichever storage driver backs the workspace.

### Write-time structure and subtractive liveness

Most continuity problems begin at write time through unstructured notes that drift and bloat until nothing can be trusted on reload. contexture records work as typed, append-only events and settled findings grounded by exact references, then relies on subtractive liveness: as tasks finish, threads resolve, or decisions supersede earlier ones, the agent closes resolved entries by reference during the work itself so a fresh session boots onto only the unclosed working record. Mechanical integrity checks (`ctx unit audit`) enforce record structure.

### Convention-enforced extensibility and role separation

contexture grows without forks by composing every module, storage driver, workflow rhythm, and stream filter under one shared boot sequence, one generated law layer (`AGENTS.generated.md`), one `ctx` CLI doorway, and one pluggable storage contract. Standing repository policies live in overlays (`AGENTS.workspace.md` and `AGENTS.local.md`), repeatable workflows live in `.contexture/rhythms/`, and optional capabilities live in catalog extensions.

### Five core pillars

- **Units**: Scoped working memory for a task or deliverable: current state, living backlog queue with acceptance criteria, append-only event journal, and settled findings grounded by exact references. See [The record](docs/the-record.md).
- **Rhythms**: Plain-text workflow checklists that govern outcomes and verification gates without imposing rigid bureaucracy. See [Rhythms](docs/rhythms.md).
- **Subagent lanes**: Isolated dispatch sandboxes managed through `ctx lane` that keep subagent traces out of the main journal and return self-sufficient reports. See [Units and subagents](docs/units-and-lanes.md).
- **Overlays**: Team-shared rules (`AGENTS.workspace.md`) and personal machine preferences (`AGENTS.local.md`) that amend the composed law layer without editing or forking the base convention. See [Overlays](docs/overlays.md).
- **Stream compaction (`ctx run`)**: Shell commands run through `ctx run <cmd>` (or pipe into it), collapsing verbose diffs, listings, and logs while preserving exact exit codes and full diagnostic detail on failure; binary output and anything it does not shorten pass through byte for byte. See [The engine](docs/the-engine.md).

### Human habits and non-AI teammates

Day-to-day ceremony stays slim: confirm the unit and rhythm at boot, approve plans before workspace writes, and run a handoff before resets. Teammates who never prompt an AI still benefit from explicit rules in `AGENTS.workspace.md`, recorded verification proof on pull requests, and optional documentation freshness checks.

For the full `.contexture/` drawer layout and file ownership classes, see [The engine](docs/the-engine.md#the-drawer-layout).

## Builtins and catalog extensions

### Shipped builtins

Five modules ship inside `base/.contexture/modules/` and work out of the box with no installation:

- **`unit`**: Owns the unit record (state, backlog, journal, knowledge, audit, search, and lifecycle operations) over the storage layer.
- **`lane`**: Manages isolated subagent dispatch lanes (`create`, `record`, `report`, `show`).
- **`rhythm`**: Lists workspace, installed, and builtin rhythms, displays a rhythm whole, and reports the rhythm in force with its next gate.
- **`store`**: Declares and manages schema-checked generic data containers through `ctx store`, and manages `storage.*` settings via `ctx store config` (the storage driver itself changes only through a driver extension's install and uninstall).
- **`run`**: Provides the baseline diff, directory listing, and log compaction filters for `ctx run`.

### Optional catalog extensions

Optional extensions live in `.contexture/catalog/` (with `./extensions/` as fallback) and install into `.contexture/extensions/` via `ctx extension install <name>` (and uninstall via `ctx extension uninstall <name>`, whose keep or delete answer for an extension's module data is the human's: `--keep-data` keeps it reachable for a later install, `--delete-data` removes it). A driver extension's install moves the record from posix into its driver and its uninstall moves it back, the old copy backed up or deleted as the human answers (`--backup-old` or `--delete-old`). Inspect available extensions, versions, and live host readiness read-only via `ctx extension search` (every entry of the local folder, the configured catalogs, and the official; `--fetch` fetches the remote catalog lists on the human's go), `ctx extension info <name>` (cache-first; `--fetch` fetches the catalog list and tree on the same go), `ctx extension catalog` (the local folder's compatibility listing), and `ctx extension list`. A workspace configures more with `catalog.<name>: <address>` lines, and `ctx extension catalog add|remove|list|update` manages them; the official catalog is the default `ahmetegesel/contexture/extensions@v<version>`, turned off by `catalog.official: none` ([docs/adoption.md#the-module-catalog](docs/adoption.md#the-module-catalog)). Extension installation runs **only on the human's explicit go at the act** (boot never installs extensions, and the verb itself checks no go).

| Extension | Kind | What it adds | Guide |
| :--- | :--- | :--- | :--- |
| `docs-discipline` | feature | Corpus-first documentation discipline with read/write verbs, freshness checks, and a close gate (change-aware checks require `git`) | [extensions/docs-discipline/README.md](extensions/docs-discipline/README.md) |
| `ast-doc-graph` | feature | TypeScript AST and documentation graph for symbol, call-graph, rule, and pitfall queries | [extensions/ast-doc-graph/README.md](extensions/ast-doc-graph/README.md) |
| `toolchain-filters` | feature | Test runner and compiler output filters (pytest, vitest, jest, cargo test, go test) for `ctx run` | [extensions/toolchain-filters/README.md](extensions/toolchain-filters/README.md) |
| `starter-rhythms` | feature | Starter work and debug rhythms to copy and edit into your team's own | [extensions/starter-rhythms/README.md](extensions/starter-rhythms/README.md) |
| `git` | feature | Gitignore strategy, branch and worktree mechanics, and boot ground checks as a law-only module (explicit choice, never a default) | [extensions/git/README.md](extensions/git/README.md) |

For full catalog notes, module aliasing, and reproducing declared extensions on a fresh clone, see [docs/adoption.md#the-module-catalog](docs/adoption.md#the-module-catalog) and [docs/extensions.md](docs/extensions.md). To author your own module or extension, run `ctx extension guide` and follow the built-in `authoring` rhythm (`ctx rhythm show authoring`); the contract's depth is in [docs/modules.md](docs/modules.md) and [docs/extensions.md](docs/extensions.md).

## Docs

### Core architecture and concepts

- [The record](docs/the-record.md): Unit artifacts, liveness, closure, and query syntax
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

This repository builds the convention; the shippable core is tracked under `base/` and catalog extensions under `extensions/`, while the live root (`AGENTS.md`, `.contexture/`) and the agent-facing corpus stay untracked working state. Edit `base/` and `extensions/` directly, run targeted tests from `tests/` (`bun run test:changed` or `bun run test:<project>`, plus `bun run test:prerelease` and extension manifest version bumps before tagging; see [tests/README.md](tests/README.md) and [docs/extensions.md](docs/extensions.md)), and apply `base/` class-aware onto your live drawer following [docs/adoption.md#payload-classes-and-syncing](docs/adoption.md#payload-classes-and-syncing). The engine and the storage core are one native binary built from `base/crates/` (Rust stable, no crate beyond the standard library): a checkout holds it only after `bun run build:native` from `tests/` builds it and places it in `base/`, which the suite's global setup also does before any test, so build first before anything runs from `base/`. A `v*` tag starts the release workflow (`.github/workflows/release.yml`), which builds the binary for each shipped platform and publishes the tag's GitHub Release with each platform's archive, its bare `contexture-<triple>` asset, and `SHA256SUMS`; `bun run release:archive <triple> <binary> <out>` from `tests/` assembles one archive the same way locally. The hosted test workflow (`.github/workflows/test.yml`) runs `cargo test` and every vitest project on macOS and Linux for each push to `main` and each pull request, informing and never gating a release.
