# The engine

## What the engine is

The engine is the part of contexture that runs and checks: the instruction files, the records' declarations, and the programs. It is plain files and one native ctx binary installed once per machine on the PATH. `install.sh` places the release's bare asset for the platform, its checksum checked, and `ctx init` writes each workspace's drawer, whose runtime is one absolute link to that binary, `.contexture/runtime`, with the seven storage and data paths as links relative to it on unix, and one `runtime.exe` copy with the seven entries as hard links (plain copies on a volume without hard links) on Windows. The binary is the engine itself (discovery, help, dispatch, the run engine, the hook runner, the search fan out, the configuration owner, the composer, and the extension installer) and the storage core beneath it, with the shipped extensions' remaining scripts above it. There is no service, no database, and no runtime to install beside it.

The division of labor is deliberate. The model does the work; the machinery holds the line. A record kept by memory drifts, so the parts that must not drift are mechanical: the shapes are declared records, and the checks run at fixed points. Quality comes from the machinery, not from the model remembering.

For agents, the CLI is the single doorway: you discover contracts with `ctx help`, run ctx verbs directly, and reach the record strictly through its verbs (`ctx unit`, `ctx rhythm`). Raw shell commands run through `ctx run <cmd>` (or pipe into it) so their output is compacted; never wrap a ctx verb in `ctx run`. Large raw logs are searched and read around their hits, never read whole. `ctx <module> help --usage` prints only a module's declared usage lines and stays the visible quick card for the new commands.

## The instruction files: the loader every turn

A coding harness reads its repository instruction file before it acts. In a contexture workspace `AGENTS.md` is the loader: the only file guaranteed to be in front of the agent every turn, and deliberately a few lines. Its first instruction runs `ctx compose` (which composes or verifies the generated layer), then loads `AGENTS.generated.md` whole from the workspace root, then chains `AGENTS.workspace.md` and `AGENTS.local.md`. The second instruction frames the layer it loads: its generic sections are `@laws`, `@layout`, `@module`, `@boot`, `@interact`, `@rhythms`, `@subagents`, `@refresh`, `@close`, `@handoff`, and `@update`; every module adds its own sections, clauses, and duties, so the layer carries more than that list, and each duty is followed as steps in its framed order, gates included; the laws bind. The startup check stays short and front-loaded. An absent engine or a refused compose is a broken payload: the instruction stops and reports the compose's error line, which names the missing or refused path, never booting on a stale or partial layer.

The four delivery files split by ownership. `AGENTS.md` is the base loader; the generated layer is the composed law set, the core law source plus the installed modules' preambles and clauses; `AGENTS.workspace.md` is the shared, tracked amendment; `AGENTS.local.md` is the personal amendment. The loader is the every-turn cost, about a kilobyte; the generated layer and the overlays are boot reads. The generated layer is gitignored and built at install and boot, never edited.

The sections below are the blocks the generated layer carries, in the order the core law source fixes:

| section | what it carries |
|---|---|
| `@laws` | the slug-addressed laws |
| `@layout` | where every file lives and what it is for |
| `@boot` | the sequence that starts every working period |
| `@record` | the record's containers and artifact map |
| `@journal` | notes, waits, and their workflow |
| `@backlog` | scopes and plans |
| `@query` | how the agent decides what to load and read |
| `@interact` | how the agent treats the human |
| `@rhythms` | the rhythm contract and the default design loop |
| `@subagents` | the dispatch contract |
| `@refresh` | the retired artifact sweep (no refresh sweep) |
| `@close` | period end and unit close |
| `@handoff` | the proof before context death |
| `@update` | how the base evolves upstream |

The loader names the generic core sections only: `@laws`, `@layout`, `@module`, `@boot`, `@interact`, `@rhythms`, `@subagents`, `@refresh`, `@close`, `@handoff`, and `@update`. The four record sections (`@record`, `@journal`, `@backlog`, `@query`) are the unit module's framing, supplied by its laws file; each `@module` preamble belongs to its module.

The core law source fixes the block order; the installed modules' law fragments append under these keywords, and a new keyword creates a custom section after `@update`. The git package is the worked example: its laws create the `@git` section after `@update`. The module preambles stand after `@layout`, before `@boot`. A module whose installed name differs from its original (an automatic clash name or an `--as` alias) is framed: one indented line under its `@module` header, `(module <installed>, originally <original>)`, and the same parenthetical at the end of every law clause it contributes in every block.

### The laws

The laws are the spine of the whole system, loaded whole at boot in the generated layer. Each law reads `slug: statement`, and a reference addresses the slug, as in `@laws#verify-before-close`. Core laws include:

- `source-of-truth`: the record is the work's durable memory, what a fresh context resumes from: the events that happened, the decisions made, and the state they left, across compaction, tool change, and break; because the work's continuity depends on it, it holds whatever else that continuity needs, the reasons, the open threads, and the evidence behind them; the workspace and the commands' results show what is, and the loaded layer and its sequences say what to do.
- `load-only-needed`: load only what the work needs; closed units stay untouched unless the task calls for them.
- `compact-streams`: raw shell commands execute through `ctx run`; ctx verbs run directly, never wrapped in the runner.
- `writer-holds-volume`: the schema holds the shape, the writer holds the volume.
- `process-free`: process is free and human-chosen; govern the output, not the process.
- `compose-from-record`: compose from the record, never from the conversation.
- `verify-before-close`: no done without evidence, and never a claim of verification not performed.
- `harvest-the-human`: durable knowledge is surfaced by question, crystallized, and landed by the agent's judgement when it meets the bar, never just to record; a candidate that does not drops.
- `workspace-confinement`: the workspace is the boundary; the agent never roams outside it.
- `cli-doorway`: the CLI (`ctx`) is the single doorway to the runtime and the record: contracts are discovered through `ctx help`, the record is reached strictly through its ctx verbs (`ctx unit`, `ctx rhythm current`), and stderr is the diagnostic, with `--diagnose` on the engine subcommands for the runtime and storage state.
- `dont-fool-yourself`: every failure here returns something indistinguishable from a correct result, so only a mechanical check catches it; null-check the instrument (would it answer the same if the thing sought did not exist?); grep locates and reading answers; absence claims are the highest-evidence claim and license deletion; the parts must sum to the named whole; read the exit code of the command you care about; read the primary record over a derived view.

Slug addressing is what lets the set grow and the modules and overlays extend it. A positional name would force every reference to chase every insertion; a slug is stable for life, and a module or overlay can append its own laws at the end without renumbering anything. The docs module appends its laws and clauses, the lane module its dispatch clauses, the unit module its record laws, the store module its store laws, the git package its git laws, and the workspace and local overlays append their own. Slugs are unique across the generated layer and both overlays; the compose refuses a duplicate at boot.

### The overlays beside it

`AGENTS.workspace.md` and `AGENTS.local.md` sit beside the loader and extend the generated layer, by section, with `@append` or `@replace`. The workspace overlay is shared and tracked with the work; the local file is personal and yields to the workspace when they disagree. Both amend; neither may contradict a law. The order is the loader, the generated layer, the workspace overlay, then the local one; the compose checks the law slugs across the generated layer and both overlays at boot, and a duplicate refuses. They have their own page; here it matters only that the generated layer plus its overlays is what the agent actually reads.

## The record model

The record is a set of records in declared containers. The unit module declares eight (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, and `journal`), and the rhythm module declares its own `rhythm` container in its own namespace. Each container is a declaration record in the `_decl` reserved area of its module's namespace, carrying its fields, minting, moves, and removal rule. Every record carries its declared fields, built-in `ref` lines, and the four mechanical fields `_born`, `_changed`, `_change`, and `_version`. Every change in place whose bytes differ leaves one trace at `_trace/<record-name>/<version>` holding the whole record as it stood. [The record](the-record.md) carries the containers, fields, moves, and reads in full.

Writes pass the shared logic only: one pure core decides fields, declarations, moves, references, versions, mechanical fields, and traces, and the shared loop reads what the decision lacks, lands one batch, and answers. A module's own program writes records through the private door `ctx _data record-write`, which takes whole records (never a granular form) and lands all or nothing. Stores that remove records keep a fixed removal record at `_trace/<record-name>/removed`; every unit module container and the rhythm container declare `remove: "never"`, so nothing in a unit is removed.

## The artifact shapes

The shapes live in the declarations and the guides, never in a separate template file:

| artifact | its shape |
|---|---|
| the record's containers | `@record` and [The record](the-record.md); the unit verbs write them, each checked against its declaration |
| a lane | one record inside its unit with its brief, report, and handed-from scope, and journal entries in its `journal` container; `ctx unit lane delegate` composes the brief ([The record](the-record.md)) |
| a rhythm | one record of the rhythm module's `rhythm` container; `ctx rhythm write` and the installer write it from the rhythm text ([The record](the-record.md)) |
| the overlays | [Overlays](overlays.md) |

Writing is filling, never inventing: an artifact is written by filling its shape directly, with the declaration in hand as the complete form. The laws pin the record shapes and the guides carry the rest. The drift control is the write path: every record write passes the shared logic and its declaration, `ctx unit lane delegate` writes the brief's fixed blocks, and the blocks of a document are checked through their module's verbs. The overlay shape has no parser: the guide is its home, and you hold it by reading it.

### The shared dialect

All grammars speak one dialect, and it is contractual. Typed blocks start at column 0; bodies indent two; `::` opens an indented block value; `|` means alternation only; `[ ]` wraps optional parts; `->` means flow; `#` starts a comment. Whitespace is load-bearing: a block that starts at the wrong column silently breaks every query written against it.

Spellings are contractual too. A pointer names its target exactly, a section and step (`@boot 4`) or a path and symbol (`file#src/auth.ts#verify`); a vague mention is a defect. The reason is mechanical: the workspace queries with plain search, and a vocabulary word with two spellings is a search that silently misses.

The dialect governs form, never volume. It compresses how things are written, never how much: the schema holds the shape, the writer holds the volume. The grammars name the elements an artifact must carry; the rest is freestyle.

## The scripts

The runtime is the native ctx binary, one process answering discovery, help assembly, and dispatch, the run engine behind `ctx run`, the hook runner behind the hook points, the search fan out behind `ctx search`, the private readers `ctx _module`, `ctx _package`, `ctx _reserved`, `ctx _builtin`, `ctx _owner`, and `ctx _data` (the doorway a module's own programs reach their records through), the computed help's bounded child, the configuration owner, and the extension verbs with the installer and uninstaller; the workspace root is the drawer's parent, found by the shared lookup from the working folder. A sole `--version` is answered before anything else, the drawer unread: one line, `ctx <version>`, the Cargo workspace version the binary was built from, rc 0. Discovery reads two roots, the workspace modules root and the extension root (`.contexture/extensions/modules/`), listing the workspace modules first; an extension module whose name collides with a workspace module, a builtin, or a reserved name is warned and skipped, never a silent shadow, and a module whose name breaks the module name rule is warned and skipped too. Around it, modules declare their surface: a command, hook, or filter line in the module manifest, a command's help in `help/<command>`, and a filter's rules in `filter-rules/<name>`; a manifest that declares no command is silent and unlisted, and a script's header declares nothing.

The engine's builtin modules answer in process. The unit module carries the 37 `ctx unit` commands and today's quiet aliases; the rhythm module carries the five `ctx rhythm` commands over its records; the store module carries its declarations, records, check, and configuration; the lane module stays quiet aliases over the lane acts. `ctx <module> help` prints a module's verb table, `ctx <module> help <verb>` its detail, and `ctx <module> help --usage [<verb>...]` only its declared usage lines. Every new command's usage line is what `--usage` prints, including the verb-level lines for the `scope`, `plan`, `note`, `wait`, `finding`, and `lane` families.

The command line hands its text back: every engine function below the outermost entry takes the output sink, so the shipped program and tests read the same bytes and the same exit code. The sink keeps each site's broken-pipe policy. Started hook children and the storage crate's own entry programs are separate programs and stay untouched. The command line's own logic is proven by direct calls of its functions, with one outside case per verb for what only a started program shows.

### `ctx run`

`ctx run` provides zero-parameter discoverable stream compaction and command execution. It operates both as a direct runner prefix (`ctx run <cmd>`) preserving exact exit codes, and as a standard Unix pipe (`cmd | ctx run`). Runner mode selects the filter by the wrapped command's identity, read from a declared filter's `filter-rules/<name>` command line, and falls back to the signature scan when no command claims the line; on Windows the identity reads the command's name past `.exe`, `.cmd`, or `.bat`, so `npm` and `npm.cmd` make one name. A bare command is found through PATH and PATHEXT before the spawn, and a command holding a path runs as the host runs it. Stdin mode selects by the stream signature (`match:` in the rules file), sampled from the first 40 lines. The run module's own filters come first, then the workspace modules, then the extension modules, each by name; when two filters claim one command or signature the first by that order serves and one stderr line names both and `run.filter-prefer`, whose space separated list of `<module>/<filter>` (managed through `ctx run config`) settles the clash silently with the first listed claimant. The retired `priority` field is refused at its rules line.

A filter is declared by a `# filter:` line in any module manifest, its rules in `filter-rules/<name>`; the selection takes the workspace modules before the extension modules, name order in each root. The run module's three filters (`diff.awk`, `list.awk`, and `log.awk`) are built into the binary and answer first, in process, from the command and signature patterns their files declared, so a drawer holds no run filter and still answers all three. A declared filter's rules file is its contract: `match:` for the stream signature, `command:` for the command identity, `stream: merged` for filters that need the command's stderr inside the filtered stream, and `format-only:` for filters whose marker-less reductions are layout rather than lost content; a `default: true` filter is the fallback after every claim, before the builtin log filter. A declared filter, any program in any language, runs in the caller's working folder with the ANSI stripped clean stream on stdin, `COMPACT_EXIT` in the environment, its stderr discarded and no module tag or folder, and a builtin filter starts none.

The guards are strict: empty or grown output falls back to the exact copy of the command's stdout (the joined stdout and stderr text under a `# stream: merged` filter), a shrinking filter without a notice line falls back to the exact copy unless it declares `# format-only`, a notice-only output passes through so a false-green signal is never hidden, and command stderr stays visible, whole on failure or empty stdout and tail-capped with its own notice otherwise. A reader that closes the pipe early (`| head`) stops a raw passthrough, the binary one included, and the run still writes the command's stderr and answers its exit code. A binary stream (a NUL byte in its first 8000 bytes) bypasses every filter, `--filter` included, so a filter never receives one.

Building your own verb, hook, or filter? The module contract is in [Modules](modules.md).

### The drawer lookup and the format gate

Every call that needs a drawer reads it through one shared lookup. It starts from the process's logical working folder, tests each ancestor for a `.contexture` folder holding the workspace configuration file, and answers the nearest one. A `.contexture` folder without that file is no drawer and the walk continues past it; the filesystem root is the last ancestor tested. `CTX_CEILING_DIRECTORIES` (folders separated by `:`) names a folder that is itself tested and stops the walk there, inclusive; an inherited `CTX_ROOT` plays no part in the lookup, and a `CTX_DIR` naming any drawer other than the walked one refuses, naming the working folder and both paths. The drawer's parent is the workspace root. No drawer at all refuses, except the verbs below, with one line naming the working folder, the ceiling in force, and `ctx init`.

The same lookup reads the drawer's record format. `record.format: 2` is current. An absent `record.format` reads as current format 2. A drawer's engine entry (a regular file named `ctx` or `ctx.exe` at the drawer's top) and an explicit `record.format: 0` read format 0, the shell era; every call but `ctx migrate` refuses one line naming the shell-era drawer and `ctx migrate`. An explicit `record.format: 1` reads a migration-pending workspace: it admits only `ctx migrate`, the extension verbs `install`, `update`, and `list`, the extension catalog verbs `add`, `update`, and `list`, `ctx --version`, every help form, and the private hook reads (`ctx _data root` under `CTX_HOOK_POINT=install`, and `root`, `get`, `list`, `scan`, `search` under `CTX_HOOK_POINT=upgrade` while the freeze is held); every other command refuses rc 1 with `ctx: this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)`. A number above 2 refuses naming the number and, when the configuration carries `record.written-by`, the ctx that wrote it (`ERR_INVALID_TRANSITION`); a value that is not a non-negative integer refuses naming the configuration (`ERR_INVALID_ARGUMENT`).

The verbs that answer without a drawer: `ctx --version` (one line, the version the binary was built as), `ctx init`, `ctx help`, a bare `ctx`, `ctx help --all`, and `ctx run` (with the builtin filters alone, its own `TMPDIR`, and `ctx run config` refusing); the argument private readers `ctx _module`, `ctx _package`, `ctx _reserved`, and `ctx _builtin` answer too, since their input is an argument, not the record. Every other public verb and the private `ctx _hooks`, `ctx _data`, `ctx _owner`, and `ctx _store` entries refuse one line naming the working folder, the ceiling in use, and `ctx init`.

## The storage contract (contract 6)

The record engine is decoupled from how any backend stores its bytes, and the record logic lives in one place. The pure core crate (`base/crates/ctx-core`) decides every record rule and reads no storage, file, environment, clock, process id, folder, binary path, or standard input, writes no stream or file, exits nowhere, starts no program, sets no signal, and holds no state in a static; the governance purity census holds the crate to it. The shared loop crate (`base/crates/ctx-loop`) carries a decision out: it opens the storage once for the workspace and reads what the core lacks through its front door in process, lands one batch, and answers; `ctx unit`, `ctx rhythm`, `ctx lane` (aliases), and `ctx store` all run through it, so every backend prints the same text for the same record and no module, driver, or loop holds record logic.

The storage layer serves module-owned records only. The app opens the storage once for the workspace and every caller, the shared loop, the configuration verbs, diagnose, the search modes, the private data door, and the storage move, calls the storage front door in process, which re-reads the record format and the configured driver at every call; the resolver program is a thin shell over that front door, and only an extension driver starts a child. A module's own programs reach their namespace through `ctx _data`, a module reads another module's record through that module's ctx verbs, never through the doorway. The docs corpus reaches the storage layer through the docs module's own typed layer: its data lives as declared records in the docs namespace, its 25 containers each declared as a record.

### Contract 6 and the descriptor

A driver is store-only under contract 6: it keeps `capability`, the plain facts of `storage.health <namespace>` and `storage.healths <namespace>...`, the place of a namespace's data through `storage.place <namespace>`, the six store functions, raw listing and scanning, its locks, bytes, batch recovery, condition and promotion, and posix's `storage.leftovers` and `storage.sweep`. `capability` answers the store-only card: `{"driver","version","contract":"6","store":[list, get, put, delete, batch, scan],"search_modes":[...],"optional":[...]}`. The descriptor version is `6.0.0`, the card carries no record function family, and `search_modes` puts `exact` first with optional driver-registered faster modes after it. The optional tokens are `store` (implied by the family), `store.promote` (the driver reads a declared fallback root and moves a key prefix from it to the root), and `store.cond` (the driver serves conditional writes).

The resolver's handshake reads the card before a driver serves a call: it must read contract `"6"`, carry no record function family, declare the six store names in fixed order, register its search modes as unique name and description objects with `exact` first, and agree with its optional tokens. The handshake tails name contract 6 (`declares contract '<c>', not 6`, and kin). `storage.healths` and `storage.place` are contract 6 methods beside `storage.health`, never card functions or optional tokens: `storage.healths` answers one compact plain-facts JSON line per asked namespace in asked order, and the freeze drain asks it once a round for every declared namespace; `storage.place` answers `{"namespace","root"}`, a folder relative to the workspace or empty when the driver keeps no files. A driver reports only plain facts (`made`, `readable`, `writable`, `present`, `locked`), never a verdict; the resolver turns them by one ordered table into the health verdict. The handshake runs at dispatch for every driver except the bundled posix driver, and its verdict is cached in the drawer's scratch folder while still valid against the driver executable, the running program, and the configuration.

Contract 6 also knows the reserved `_decl` and `_trace` areas at the top of every module namespace: the key checks that classify them live in the pure core's shared key predicate (`key_admits_for`, `reserved_area`), which the resolver's front door, the posix leftovers probe and sweep, and the driver's plain `present` fact all call. A list, scan, health presence, or leftovers walk hides the reserved areas and never counts them; a reserved-prefix listing is served only through the shared record path's admission, while module and plain store paths hide and refuse it.

The front door above the driver keeps the key pattern, declaration validation, exact search, and the health verdict. Before any driver runs, the resolver checks that each key segment opens with a letter or a digit and holds only letters, digits, dot, underscore, and dash, at most 200 bytes a segment and 512 a key, that each key matches the namespace's declared key pattern, that no non-last segment ends with the namespace suffix under a variable-depth key, and that a value is at most 16 MiB. The driver checks under its namespace lock that a key does not collide after case folding, Windows reserved device names, and trailing dot or space rules.

### The functions

The driver's own methods are `capability`, `storage.health`, `storage.healths`, `storage.place`, and posix's `storage.leftovers` and `storage.sweep`. The six store data functions are:

| function | argv | stdin | answer |
|---|---|---|---|
| `store.list` | `<namespace> [<prefix>]` | none | `{"namespace","keys"}`: every key the pattern admits, bytewise; the optional literal prefix narrows it |
| `store.get` | `<namespace> <key> [<key>...]` | none | one key: its raw bytes; absent rc 1 `ERR_ENTITY_NOT_FOUND`. Two or more: `{"namespace","items":[...]}` in the asked order, each `{"key","value"}`, `{"key","value_b64"}` for bytes holding a NUL, or `{"key","missing":true}` |
| `store.put` | `<namespace> <key>` | the raw bytes | `{"namespace","key"}`; atomic per key |
| `store.delete` | `<namespace> <key>` | none | `{"namespace","key"}`; removes folders the delete empties, never the root |
| `store.cond` | `<namespace> <put\|delete> <key> <fingerprint\|absent>` | the raw bytes for a put | the same answer as the put or delete it stands in for; the read, compare, and write in one call under the namespace lock; a changed value refuses `ERR_CONFLICT`, `absent` meeting a stored key refuses `ERR_ENTITY_EXISTS`, nothing written; an external driver declares `store.cond` to serve it |
| `store.batch` | `<namespace>` | the action lines (`action=put\|delete`, `key=<escaped>`, optional `if-match=<fingerprint\|absent>`, `value_b64=<base64>` for a put) | `{"namespace","actions":N}`; all or none, every condition checked under the namespace lock before the first act; the first failure reads `store.batch: error: action <n> (<op> '<key>'): <message> (<CODE>)` |
| `store.scan` | `<namespace>` | none | `{"namespace","items":[{"key","value_b64"}]}`: every admitted key, bytewise, raw value base64, no limit |
| `store.search` | `<namespace> <mode> [<limit>]` | `query=<escaped>` | `{"namespace","query","mode","total_matches","results":[...]}`; limit 0 answers every result |
| `store.promote` | `<namespace> <prefix>` | none | optional (`store.promote`, posix alone): moves the prefix from the fallback root to the root; `moved`, or `none`; an empty fallback root is removed |

The shape of a batch's condition lines is checked in the pure core and called at the resolver's gate on every `store.batch` wire before any driver, so every caller meets it alike. The exact search is answered in the pure core at the resolver's front door over the driver's raw scan values, filtered by the key rule and the namespace's pattern; other registered modes are checked against the card and forwarded to the driver's `store.search`.

### The driver's behavior test

The storage core holds a driver's behavior to posix with a differential behavior test, a private tool beside the resolver (`storage/scripts/driver-behavior`, the native ctx binary, a link to the running ctx in a machine drawer, no summary line, so never a verb), carried in the binary. Its 104 steps cover the card, the empty store, the six store functions, values, errors, conditions, promotion, the reserved areas, and restore; its steps and the storage README's contract 6 description are the driver contract's evidence. Its caller is the extension installer: the installer runs it on an incoming driver part after the extension files land and before the driver's prepare hook, rc 0 letting the install go on and any other answer refusing it. A driver author runs it by installing the extension into a throwaway workspace. Each step compares the exit code, the stdout bytes, and the stderr shape (same function before `: error: ` and same code in its last parentheses). The answer is one stdout line naming no path: `driver behavior: same: <name> answers the <n> steps as posix does` (rc 0), `driver behavior: differs at step <id> (<title>): <what differed>` (rc 1), or `driver behavior: cannot run: <reason>` (rc 2).

### Configuration precedence

Driver selection follows deterministic precedence: a CLI `--driver` override, then `CTX_STORAGE_DRIVER`, then the workspace configuration key `storage.driver` (written by a driver extension's install, removed by its uninstall; `ctx store config` refuses a hand switch of the driver), then the default `posix`. Both overrides read only: every other dispatched function is a write, and a write through an override whose driver differs from the configured one refuses rc 1 naming the configured driver, nothing written. The resolver's freeze pass is the one exception: the move's own writes pass under a live freeze.

One native configuration owner serves every configuration verb (`ctx config`, `ctx search config`, `ctx store config`, `ctx run config`, `ctx extension`, `ctx unit diagnose`), and `driver-resolver` reads `storage.driver` through the same reader. Reads accept `:` and `=` separators with trimmed horizontal whitespace, unwrap matching quotes, strip inline comments outside quotes, and take the first non-empty match; writes always emit canonical `<key>: <value>`, deduplicate repeated keys in place, serialize under `.contexture/tmp/locks/config.lock` with a 60 s wait, stage and atomically rename, and preserve unrelated lines, comments, blank lines, CRLF, missing trailing newlines, and 0-byte files byte for byte. `ctx config load`, `get`, and `schema` are read-only and assemble effective configuration across core and discovered module schemas, excluding `extension.*`. `ctx store config`, `ctx search config`, and `ctx run config` are the same owner verb over the `storage`, `search`, and `run` namespaces.

### Exit tiers, atomicity, and interruption

Every function answers in three tiers: `0` success; `1` a semantic refusal (input or a record rule); `2` a storage or driver failure (driver not found, failed handshake, IO error, lock contention, a write the backend refused). A backend never prints a success answer for a write that did not land. Each write lands whole or not at all: the shared logic lands its planned actions, data and traces together, through one `store.batch` under the namespace lock, and posix keeps an undo log so a failed rename or removal rolls earlier steps back. Concurrent writers of one record serialize: a conditional write whose fingerprint no longer names the stored value refuses `ERR_CONFLICT`, and the other write lands.

An interrupted call (HUP, INT, TERM) exits through its cleanup: the writing verbs remove the turn the shared loop holds and exit 128 plus the signal, a driver call removes the scratch files it made, a held namespace lock is released, and a posix batch killed among its renames is rolled back by the next call of its namespace that writes or reads its data from the undo log its stage holds on stable storage before the first rename.

A storage move stops every writer at once: the resolver owns a storage moving freeze checked in both dispatch arms before the key and value gate reads any stdin, so every module write meets it. Its marker is a folder of the drawer's lock folder, holding the move's target driver, its source driver, then its holder pid. `driver-resolver move-freeze <pid> <target>` takes it and answers rc 0 only after the drain: a writer that passed the check just before the marker landed can still commit after waiting up to 60 s for its namespace lock, so the take asks `storage.healths` once a round through the source driver for every namespace and waits until none reads locked for 20 quiet rounds in a row. The lock directory's protected objects, including the freeze marker and the gate's staged files, are made under the resolver's held guard, so a signal handler removes them.

### Split-brain prevention

If a non-posix driver is configured and its executable cannot be resolved or fails its handshake, the engine halts with exit code 2 (`ERR_DRIVER_NOT_FOUND`, or `ERR_DRIVER_PROTOCOL`). The engine never falls back silently to `posix` when another driver was configured, and no verb opens a record outside the driver. Two guards hold every verb to the driver: the governance project's static store-bypass check, and the pre-release driver smoke set (`bun run test:driver-smoke`), which drives every command family under the suite's thin second driver.

### Available drivers

- Baseline POSIX driver (`posix`): the zero-dependency driver in the storage core at `.contexture/storage/drivers/posix/driver`, the native ctx binary, a link to the running ctx in a machine drawer, starting no process for any call. It keeps each key of a declared namespace as a file under its root (`<root>/<key><suffix>`), so a module namespace's records sit under its declared root. Its scan reads a namespace in one process and one pass; a value it cannot read drops the pass and the scan restarts from a fresh listing, refusing rc 2 naming the first value it still cannot read. The exact search is answered in the core at the resolver's front door over the driver's raw scan values, and the driver reports only plain health facts.
- Driver extensions: the catalog ships none; driver extensions are off until the storage move is reworked, so an install refuses up front at either record format, `ctx migrate` refuses in a workspace whose configured driver is a driver extension's, and an uninstall at record format 2 refuses before the storage moving freeze is taken (each rc 1 `ERR_INVALID_TRANSITION`). When reworked, a third-party driver extension plugs in through store contract 6, held to posix by the behavior test at its install. The test suite's fixture driver extension (`tests/fixtures/storage-fixture`, driver `fixture`, `# format: 1`) is the worked one: a thin Rust program that runs the product file driver under another name at another place, adds the suite's fail and slow switches, scan-flip capture, and prepare, finish, and cleanup hooks, and answers what posix answers.

## The CLI

The full command surface is the commands table's: 37 `ctx unit` commands, 5 `ctx rhythm` commands, today's verbs as quiet aliases, and the other modules unchanged. `ctx help --all` lists every module; `ctx <module> help --usage [<verb>...]` prints only usage lines.

### `ctx unit`: the record's commands

- **The unit and its scopes**: `ctx unit begin`, `close`, `reopen`, `update`; `ctx unit scope begin`, `turn-to`, `park`, `conclude`, `drop`, `reopen`, `update`; `ctx unit plan add`, `tick`. Every act that writes into the unit may carry `--rhythm="<name> <N> <GATE>"`; the stamp lands on the unit's `rhythm_stamp` field and the answer prints the next gate.
- **Notes, waits, findings**: `ctx unit note add`, `let-go`, `update`; `ctx unit wait on`, `arrived`, `let-go`, `update`; `ctx unit finding settle`, `replace`, `withdraw`, `update`.
- **Lanes**: `ctx unit lane delegate`, `record`, `report`. A lane is one record inside its unit; `ctx unit load <unit> --lane=<lane>` is a child's boot and `--lane` is no flag on any other act.
- **Reads**: `ctx unit load`, `get`, `history`, `refers`, `events`, `search`, `check`. The kept reads and tools beside them are `ctx unit list`, `diagnose`, and `migrate --sweep`.

Each kind's update names one labelled part, one granular form (`--replace`/`--with`, `--add`, `--set`), and changed or wrong with its why. Nothing in a unit is removed: a note or wait is let go, a finding withdrawn, a scope dropped, a unit closed. Every reference-writing act refuses a reference to nothing in the core's own decision. The answer of an update lists `what refers to it: <addresses>`, omitted when nothing refers to it; no load prints a corrected-since line.

`ctx unit check <unit> [<container>]` checks every record against its declaration: clean prints `checked unit <unit> against the declarations: <N> records, every one as declared`; a break prints a header and every break line, rc 1. `ctx unit get <address>...` reads one or more addresses across owners; a removed store record or docs entry answers removed with its why and at, rc 0. `ctx unit load` keeps its pages as today, sections in the record model's order, `load-end` after the last page, and the one rhythm line `rhythm: ...` in place of the old block. `ctx unit list` lists active units with each next move; its first listing of the day probes leftovers and prints the leftovers nudge.

Today's verbs run as quiet aliases, naming the new verb's answer until the stable version, except the verbs with no new verb: `ctx unit audit`, `ctx unit stamp`, and `ctx unit refresh` answer rc 0 with one line saying they are gone and where the act lives now; `ctx unit board` answers as the load; `ctx unit record` answers as a note about no scope; `ctx unit objective` and `ctx unit refs` answer as updates; `ctx unit task ...`, `ctx unit entry ...`, and `ctx unit finding ...` map to the record commands; `ctx unit transfer` refuses naming the acts that replace it. `ctx unit close` is the same act and now requires `--outcome`. The alias rule is one rule: an alias runs with what the old verb took; a fact the new act requires and the old verb never took is recorded as `not_said`, never invented and never refused. `ctx lane create`, `record`, `report`, and `show` are quiet aliases over the lane acts; `ctx rhythm` is the rhythm's home and no alias.

### `ctx rhythm`

`ctx rhythm list`, `show`, `current`, `write`, and `remove` read and write the rhythm module's one `rhythm` container: one record per copy, the workspace's keyed `<name>` above an extension's keyed `<extension>/<name>` above the builtin `authoring` carried in the binary. `ctx rhythm current <unit>` reads the unit's `rhythm_stamp` field and prints the one line the load carries labeled `rhythm:`, in force, completed, stale, or none. `ctx rhythm write` takes the workspace's whole copy on standard input in the layout `show` prints; `ctx rhythm remove` marks the workspace copy `out_of_use` in place with one trace, keeps the record, and a later write brings it back. The installer writes an extension's rhythm files as records on install and update (untraced) and removes them on uninstall.

### `ctx store`

The store module is the free container module: a workspace keeps generic data in a declared container with no module of its own. Its grammar is verb first, the operand being the path after `store#` in an address:

```bash
ctx store put containers/<name> --description="..." --minting=given|generated [--add-fields="<field line>"]...
ctx store get <container>/<id> [--json]
ctx store list <container> [--<field>=<value>]... [--json]
ctx store list containers [--dropped] [--json]
ctx store put <container>/<id> | <container> [--<field>=<value>]... [--add-<field>=<item>]... [--unset=<field>]... [--stdin=<field>]
ctx store set <container>/<id> [the same write forms, --remove-<field>=<item> too]
ctx store delete <container>/<id>
ctx store check <container> [--declaration=<file>]
ctx store check --leftovers [--sweep [--dry-run] [--delete]]
ctx store search "<query>" [--container=<c>] [--type=<t>] [--mode=<m>] [--limit=<n>] [--json]
ctx store config <load|get|set|unset|schema> [args...]
```

Every container is a declaration record in the store namespace's `_decl` area; the old address `containers/<name>` maps to it as a kept alias. A declaration states `description`, `minting`, `fields` lines, and the removal rule: `remove: "never"`, `remove: "free"`, or absent retired; a removed name of a free container may be written again at the version after its last one while older traces stay, and a retired name is refused naming the removal and its reason. Every write is checked against the declaration, carries mechanical fields, and leaves a trace; `ctx store delete` retires the id. `ctx store get`, `list`, and `search` read records; `ctx store check --declaration=<file>` names the records a changed declaration would break. The store's `ctx store config` verb is the storage configuration's one owner verb over `storage.*`. Records are stored in the unit record dialect with `ref` as the built-in list of full addresses; ids are unique whatever their case and never handed out again; a generated id is the date and five random characters.

### `ctx migrate`: the workspace's format and its steps

`ctx migrate` is the update path: install the new machine ctx first, run `ctx migrate --dry-run` from the workspace root, read the plan, and run `ctx migrate` on the human's go. `record.format: 2` is current, 1 is a migration-pending workspace, 0 is a shell-era drawer, and a number above 2 belongs to a newer ctx. The plan prints `ctx migrate: plan (record.format <n>, written by ctx <version>)`, then the pending steps in run order, each with its changes. A dry run takes no lock, makes no backup, writes no stamp, and leaves the `.contexture` tree byte equal; it runs each module's upgrade hook only in a scratch copy of `.contexture` under `.contexture/tmp/migrate-preview-<pid>-<module>` with `CTX_MIGRATE_DRY_RUN=1`, relaying its issues on stderr and removing the copy. It closes `dry run: <n> steps, nothing written`, or `nothing to migrate, nothing written`. On Windows `ctx init` and `ctx migrate` run the same steps.

A run prints its step count, backing the changed data up under `.contexture/backups/migrate-<stamp>/` with a `MANIFEST`, `config.before`, the pre-rewrite bytes under `files/`, runtime copies, and each changed module namespace under `extensions/<module>/`. Each completed step is stamped under `.contexture/tmp/migrate/state/`, so a rerun skips what stands and repeats only what is pending; the steps are idempotent, and a success removes the state folder. A run closes `migrated: <n> steps; record.format 2, written by ctx <version>`.

The steps, in order:

- `runtime-anchor`: normalizes a drawer whose runtime is not the anchor shape to one absolute link and seven relative entries, leaving `record.format` as it is; a runtime of plain copied files runs as it stands.
- `records-2`: converts the old unit files (state, tasks, entries, findings, lanes, and rhythm files) into records of the declared containers, and store and idea records into their records. Every old piece that fits no declared field lands in its record's `original` block unchanged, and stored pointers stay as written; old `@anchor` lines are dropped and counted; a unit's last stamp is carried into its `rhythm_stamp` field (an unparseable stamp is counted and left off); a no-rhythm file is left in place and named. The dry run prints per-unit counts, renames, and original-text counts.
- `extension-data-format`: runs each installed module's `# hook: upgrade <program>` under the held freeze when its manifest's `# data-format:` is higher than its install record's; the hook converts and hands back one list of record writes per doc on stdout in the private door's wire form, and migrate lands those lists through the shared record door with the freeze token as a value. A nonzero hook or a refused landing leaves the step unstamped and `record.format: 1`, so a rerun resumes.
- `record-format`: writes `record.format: 2` and `record.written-by: <this ctx>`.
- `records-cleanup`: removes the old documents, old rhythm files, and old extension data after the switch, the backup holding them.

`format-0` remains the shell-era step for a drawer older than the v0.89 line, and a format 0 run closes with the scoped renormalize command for the team commit. The failure cases are pinned on copies: killed between two units and resumed, killed after the docs step before the switch, killed after the switch, an older ctx meeting format 2, a module declaring nothing, a doc that fails conversion (which now passes, lands as it stands, and is named by the dry run and `ctx docs audit` with what is off and the docs command that puts it right after migration), a malformed rhythm file, and an unparseable unit stamp.

### The docs extension and the migration

The docs extension declares data format 2 and version 1.16.1 in its module file and manifest, with five hook lines: `scope-in-hand`, `load-end`, `install`, `uninstall`, and `upgrade`. Its 25 containers are declaration records; 24 declare `remove: "free"` and `pitfalls` stays retired. A doc is one record with its pieces as records in their containers; a doc prints its blocks in grammar order and entries by name (the docs keep no stored order). Each write goes through the private record door with one write list conditioned on the repo version record, retrying on conflict; a removal requires `--reason=<text>`. At an unconverted corpus the install hook accepts the install and writes one line saying `ctx migrate` is owed; every docs command refuses rc 1 naming `ctx migrate` until migration runs. The upgrade hook converts every doc without stopping the migration, and every doc that does not fit lands as it stands and is named by the dry run and `ctx docs audit` with its post-migration fix command. `ctx docs nudge` reads the unit's scopes in hand as JSON data through the kept `ctx unit task list <unit> --status=progress --json` read and binds `scope-in-hand` and `load-end`.

### `ctx unit diagnose`

`ctx unit diagnose [--leftovers] [--json]` prints the workspace root, the configuration, the resolved storage driver with its source and status, the driver's descriptor as lines, the storage health over the unit namespace, and the active unit count from the record's own listing. `--json` prints one compact object `{workspace_root, config, driver, storage}`. `--leftovers` adds what the record's storage holds beyond its records: the leftovers probe skips the reserved `_decl` and `_trace` areas and counts no reserved key as a leftover. Every line prints whatever a read answered, a part it could not read named in its own line; diagnose exits 0.

## Hooks

A module declares a hook by a `# hook: <point> [block] <program> [<arg>...]` line in its manifest. The engine runs the declared hooks implicitly when that point fires, workspace modules first in name order, then extension modules; within a module its lines run in manifest line order. A `block` hook that exits nonzero stops the point rc 1 and prints `hook blocked the point at <point>: <module>: <program> (rc=<n>)`; a hook without `block` warns `hook failed at <point>: <module>: <program> (rc=<n>); continuing` and the point goes on. The manifest parser refuses every point name outside this list, and refuses a `block` word on `scope-in-hand`.

The eight point names are `scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`, `close`, `load-pre`, `load-post`, and `load-end`. Every point hook receives `CTX_HOOK_POINT`, `CTX_ROOT`, `PWD`, `CTX_BIN`, `LC_ALL=C`, its own `CTX_MODULE` and `CTX_MODULE_DIR`, and `CTX_SCRATCH_ROOT` (the firing verb's root, or the run's own), with none of another hook kind's variables. The point's context:

| point | fires | context |
|---|---|---|
| `scope-in-hand` | after the write lands when a scope is begun in hand, turned to, or turned in hand by ctx itself (plan edit including the tick-taking update, part begun in it, finding settled in it, delegate from it); a voice and no veto, no `block` word; a waiting scope concluded directly fires `scope-concluded` alone | `CTX_UNIT`, `CTX_SCOPE` |
| `scope-concluded` | after a scope's conclusion lands and its answer prints; a scope's conclusion only | `CTX_UNIT`, `CTX_SCOPE` |
| `scope-dropped` | after a scope's drop lands and its answer prints | `CTX_UNIT`, `CTX_SCOPE` |
| `scope-reopened` | after a scope's reopen lands and its answer prints | `CTX_UNIT`, `CTX_SCOPE` |
| `close` | after a unit's close lands and its answer prints | `CTX_UNIT` only |
| `load-pre` | before the page's banner (`LOAD INCOMPLETE` or `LOAD COMPLETE`) prints, on every page of the main and lane load; the refs form fires no point | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` |
| `load-post` | after the page's banner prints, before the map and body | same three |
| `load-end` | after the last page and the `load complete: pages N/N` line print | same three, the last page |

A lane's report landing fires no hook point, and the `--rhythm` stamp flag fires no hook point. The lifecycle names are `install`, `uninstall`, and `upgrade`, and carry no `block` word. Install and uninstall run the module part hooks and extension hooks after the overlay, and the installer writes an extension's rhythm records and module declaration records untraced. The `upgrade` hook runs at `ctx migrate`'s `extension-data-format` step under the held freeze: it converts and hands back record writes on stdout, migrate lands them through the shared record door with the freeze token as a value, and a nonzero hook or refused landing leaves the step unstamped.

The docs module binds `scope-in-hand` and `load-end`: `scope-in-hand` prints the nudge as work begins in a scope in hand, and `load-end` prints the unit's nudge after the last page; both read the scopes in hand as JSON data through the kept `ctx unit task list <unit> --status=progress --json` read and parse no printed text.

## Moving a record between backends

Driver extensions are off until the storage move is reworked, by the three refusals the last paragraph of this section names. As built, a record moves between storage backends only through the driver extension lifecycle: installing a driver extension moves every namespace the storage core's declaration listing names from posix into its driver, and uninstalling the configured driver extension moves it back into posix. posix is the floor and never an extension, and one driver extension is installed at a time. The installer and uninstaller drive the storage core's move engine (`store-move`) under the storage moving freeze, sharing one driver extension run; nothing irreversible happens before the move's own check passes.

Before anything is written, a driver extension run refuses rc 1 while any `CTX_STORAGE_` variable is set and while another driver extension is installed, runs the extension's declared `# probe:` program, checks each `--driver-config=<key>=<value>` against the incoming driver's `config` schema, reads the move state, and settles the old copy answer the human owns: `--backup-old` or `--delete-old`, or a terminal prompt; a run with no terminal refuses naming both flags, so the agent relays the question and never picks one. The install runs the overlay and its install record, the behavior test on the installed part, the answered settings written as `storage.<key>`, the driver's `prepare` hook, `store-move preflight`, the freeze, `store-move copy`, the `storage.driver` switch, `store-move check`, the old copy step, the release, the driver's `finish` hook, the extension's `hooks/install`, and the compose. Any failure from the behavior test through the check unwinds what ran in reverse, so the workspace reads as before. The uninstall runs the stashed uninstall hook, copies every namespace back through posix under the freeze, unsets `storage.driver`, checks, releases, then backs up or deletes the driver's own storage and removes the files. Backups live under `.contexture/backups/move-<stamp>/` and are never deleted automatically.

Driver extensions are off until the storage move is reworked, and three refusals hold, each rc 1 `ERR_INVALID_TRANSITION` with one plain line: a driver extension's install refuses up front at either record format, before any file lands; `ctx migrate` and its dry run refuse on a workspace whose configured driver is a driver extension's, naming the way out (the record moved back to the file driver by the ctx that installed the extension, `ctx extension uninstall <extension>`, before the update); and a driver extension's uninstall at record format 2 refuses before the storage moving freeze is taken, leaving no marker and no run folder and promising no recovery. The move engine also refuses a record at format 2 or above with rc 1 `ERR_INVALID_TRANSITION`, and the format 1 gate does not admit extension uninstall; the gate and the mover's refusal stand as built.

## The extension overlay: all or nothing across a kill

A feature extension's install, upgrade, kept data take back, and uninstall change the extension tree and the install record as one run. Before its first move into the extension tree the run writes its note in its stage, `.contexture/extensions/.state/.stage.<pid>/plan`: a header naming the run's kind, its pid and start time, the extension, and the workspace, then the record's checksum before and after, the uninstall hook stash, and one line per act. The next install, uninstall, or bare install of that extension settles a dead run's note before its preflight, rolling back or forward by the record. Module data holds across the kill: an uninstall's kept declaration stands before its record goes, its data deletes run only after the record is gone, and an install's kept data is taken back after its record lands.

## The drawer layout

Everything the convention installs or uses lives under `.contexture/`, except the files that sit at the repository root: the loader a harness must find there, the overlays, and the generated law layer beside them:

```text
AGENTS.md            the loader: compose or verify, then load the generated layer whole; delivered every turn
AGENTS.workspace.md  the shared overlay
AGENTS.local.md      your amendments
AGENTS.generated.md  the generated law layer: composed by ctx compose at install and boot; gitignored, never edited
extensions/             the repository's extensions folder: the tracked catalog of packaged extensions (fallback when .contexture/catalog/ is absent)
.contexture/
  ONBOARDING.md      the adoption guideline (removed when the adoption closes)
  config             the workspace configuration: record.format, record.written-by, the official catalog, the extension lines
  (engine)           not a drawer file: the ctx binary on the PATH answers discovery and its warnings, help assembly, dispatch, the run engine behind ctx run, the hook runner, the search fan out behind ctx search, the configuration owner, the extension verbs, and the private readers ctx _module, ctx _package, ctx _reserved, ctx _builtin, ctx _owner, and ctx _data
  catalog/            the workspace catalog of packaged extensions (checked ahead of ./extensions/)
  laws/              the law sources: core.md the core law source, which ctx compose composes in process
  modules/           unit, lane, rhythm, store, and workspace additions; the builtins' record containers are declared by init and migrate, and a workspace module ships its declarations in `declarations/`
  modules/unit/scripts/data  a link to the running ctx: the record's operations over the storage layer, private (no summary)
  storage/           the storage core's placed names, each a link to the running ctx: scripts/ (driver-resolver, store-data, store-clear, store-move, driver-behavior), drivers/posix/driver, and config (the storage schema); a machine drawer carries no engine entry
  extensions/        the extension overlay root: modules/ for feature modules, storage/drivers/ for drivers, rhythms/ for rhythm source files, .state/ for the installed-path records and kept declarations (retained/)
  rhythms/           the rhythm module's records: one record per copy, workspace `<name>` and extension `<extension>/<name>`
  units/             the unit module's records, under the unit namespace root; `.contexture/sessions/` is its deprecated fallback root, read until a unit moves and removed once empty
  store/             the store module's records, under its container; declarations in the reserved `_decl` area
  docs/              the docs module's records under posix (docs-discipline): the doc record and its pieces
  backups/           the stamped backups a leftovers sweep, a driver extension's move, and ctx migrate keep, never deleted automatically
  tmp/               gitignored scratch: engines and agents prefer it over system temp (created on demand; each verb stages under its own root, removed on return and swept by the next dispatch after a kill, a bounded child's group noted in it stopped first)
```

Within every module namespace the reserved `_decl` and `_trace` areas sit at the top, hidden from lists, scans, and leftovers and known to the driver under contract 6. A workspace-added module declares its data root in its `data` file, so its records sit at that root, not beside its code under `modules/`.

Three drawer facts each have one owner, and the rest of the product reaches them through it. The record root and its deprecated fallback root are the unit module's data file (`root` and `fallback_root`, read by the storage core's `store-data`); the posix driver maps the unit namespace's keys under the root, reads the fallback after it, and moves a written unit's folder from it. The lock layout is each driver's namespace lock (`store-<namespace>.lock`), the configuration writer's lock (`locks/config.lock`), and the resolver's storage moving marker (`locks/storage-moving`), all under the drawer's scratch folder while it is writable (or the per-user `contexture-<user>` folder in the system temp for namespace locks; the marker never leaves the drawer). The governance drawer literal census refuses the record roots, the database name, and the lock literals anywhere else in the storage core, the extension drivers, the engine, the composer, the extension overlay, and the module roots.

The root belongs to the harness: AGENTS.md has to sit where the harness looks for repository instructions, and the overlays and the generated law layer sit beside it. Everything else lives in the drawer. An adopting workspace keeps its own files at the root, freely; the drawer's contents are the convention's, and the two never mix. The repository that builds the convention tracks this layout mirrored under `base/` (`base/AGENTS.md`, `base/.contexture/`); its own installation at the root is untracked working state.

### One home, three classes

Placement follows the class of the file, never convenience:

| class | paths | fate |
|---|---|---|
| update payload | `base/`: the mirrored core (`base/AGENTS.md`, `base/.contexture/{storage,laws,modules/lane,modules/rhythm,modules/store,modules/unit,ONBOARDING.md}`) | applied onto the live root from tags, byte for byte |
| catalog | `.contexture/catalog/` (and `extensions/` fallback): packaged extensions | copied into a workspace when wanted; never deleted at adoption close |
| live workspace | the untracked root: `AGENTS.md`, `.contexture/units/` (and the deprecated `.contexture/sessions/` while units remain in it), `.contexture/store/`, `.contexture/docs/` (the docs module's corpus under posix), the records of a workspace-added module at its declared data root, `.contexture/backups/`, `.contexture/rhythms/`, `.contexture/tmp/`, workspace-added modules under `.contexture/modules/`, and the drawer's top files: the configuration `.contexture/config` (and the legacy `.contexture/storage.conf`), a store driver extension's own storage where its extension README names it, and a macOS Finder `.DS_Store` | never touched by an update |

A machine drawer (v0.90.0 and later) carries no engine entry: on unix its runtime is one absolute link, `.contexture/runtime`, to the running ctx, and its seven storage and data paths are links relative to that anchor; on Windows it is one `runtime.exe` copy with the seven entries as hard links (plain copies on a volume without hard links); both are written by `ctx init` and `ctx migrate`, so moving the binary re-points one link or, on Windows, re-copies the anchor and re-links the seven; the tag's platform archive carries the binary at those paths for manual extraction alone. The payload class is the tag's `base/AGENTS.md` and `base/.contexture/` texts, which the binary embeds for `ctx init` and `ctx migrate` to write; a placed binary is never a payload member.

### The native build and the release

The native ctx is not a payload member: it is installed once per machine on the PATH. Its sources are `base/Cargo.toml`, `base/Cargo.lock`, and `base/crates/` (Rust stable, the standard library alone) in six crates: `ctx` the entry, `ctx-core` the pure core, `ctx-loop` the shared loop, `ctx-engine` the command line, `ctx-record` the record engine, and `ctx-storage` the storage core, which never apply to a workspace; in a checkout `bun run build:native` from `tests/` builds it with cargo and places the dev tree's engine entry and the seven storage and data paths the tests run as the machine runtime. A `v*` tag starts the release workflow (`.github/workflows/release.yml`), which builds each unix platform's archive and the three extension archives and publishes the main GitHub Release once every archive and `SHA256SUMS` are attached. The Windows assets are their own Release, tagged `vX.Y.Z-windows` and paired with the main `vX.Y.Z`; after both hosted Windows rows at the tagged commit read green, the annotated Windows tag publishes the five Windows files with `--latest=false`.

### `ctx init`: the drawer a workspace gets

`ctx init` sets up one workspace from the running binary. It previews the plan and pauses at `Proceed? [Y/n]` (unless `--non-interactive` or `--extensions` names the choice), then builds the whole workspace in a stage under the target's scratch folder and lands it only after the compose and every selected extension finish, so a failed run leaves no half workspace. `--dry-run` prints the plan and writes no workspace file.

The staged workspace: the loader at `AGENTS.md` (created; a contexture loader replaced; a foreign `AGENTS.md` preserved untouched with the loader staged at `.contexture/tmp/AGENTS.loader.md` for onboarding to swap in), the core law source, the four builtin module folders (unit, lane, rhythm, store), the storage core's configuration schema, the onboarding text, the configuration (`record.format: 2`, `record.written-by: <this ctx>`, and the official catalog at `ahmetegesel/contexture/extensions@v<this ctx's version>`), the rhythm module's data file, the unit and rhythm containers' declaration records seeded untraced, the runtime anchor, and the seven storage and data paths through it: the storage core's five placed names (`storage/scripts/driver-resolver`, `store-data`, `store-clear`, `store-move`, `driver-behavior`), the posix driver at `storage/drivers/posix/driver`, and the unit module's data program at `modules/unit/scripts/data`. On unix the anchor is one absolute link `.contexture/runtime` to the running binary, and each of the seven is a relative link (`../../runtime` from `storage/scripts`, `../../../runtime` from `storage/drivers/posix` and `modules/unit/scripts`), so moving the binary is one re-point of the anchor and no entry link is rewritten. On Windows the anchor is one `runtime.exe` copy, and each of the seven is a hard link to it (a plain copy on a volume without hard links), every name carrying the host's `.exe` suffix; a new binary is a copy over the anchor and a re-link of the seven. The workspace carries no engine entry: the stage holds a temporary one to run its own compose and installs, and the commit does not lift it. The LF block is seeded once, last, in `.gitattributes`, and a begin line without its end refuses. The compose runs in the stage, then the chosen extensions install from the staged local catalog, the configured catalogs, and the official one, drivers first; a menu lists the local catalog's extensions (the only menu on Windows, where the shipped shell extensions are out of scope), and with none chosen the workspace is core only.

The guards: the target must be a fresh workspace (a `.contexture` entry that is a symbolic link or not a folder refuses; a drawer with a configuration refuses as already initialized, or as shell era when its format is 0 or absent; a drawer with no configuration but an engine entry or a `laws`, `storage`, or `extensions` folder refuses as shell era and names `ctx migrate`; another entry under `.contexture` refuses, save a scratch folder and a planted `catalog`; an `AGENTS.md` directory or a symlinked `.gitattributes` or `AGENTS.generated.md` refuses), and it must not sit inside an enclosing drawer. On Windows `ctx init` runs the same guards; its prompt reads the console through `CONIN$`, one stdout stream carries the output, and a Ctrl+C or a closed console removes the stage and exits 130 inside the system's five-second close budget, with a landing note that lets the next init settle a dead run's rename series.

## The completeness loop

The loop is what the machinery does with the record: it makes gaps visible at fixed points and demands repair instead of notes. Taking the stations in the order a unit meets them:

- **Boot** runs `ctx unit list` and `ctx rhythm list` for the proposal, then `ctx unit load` and `ctx rhythm current`. The load is the record's open work, not a judgment call, so you pay for what is open and nothing else; the rhythm in force names where the process stood. An explicit instruction to begin a named or immediate task is the boot confirmation: confirm briefly and proceed.
- **Work** records notes, waits, and findings as they land: a decision, a reversal, a constraint, or a wait opens a note, a wait, or a finding at the moment it surfaces, and casual question and answer turns need none. A finding settled digests the notes it settles; a wait arrives or is let go; a scope's plan lines tick as work lands.
- **Update and check** run when a statement changes: each kind's own update says changed or wrong with its why, and `ctx unit check` holds every record to its declaration.
- **Close** closes a unit with its outcome, requires every scope concluded or dropped and every wait about no scope arrived or let go, and names the findings that stand and the installed close gates in one line, or none when none is installed. Period end covers a turn, phase, or intermediate milestone and leaves the unit active; `ctx unit close` is for the whole objective and its scopes or the human's ending.
- **Handoff** runs before context death, whether that is a compaction, a tool change, or a long break: the period-end check runs if it is not done, then the bounded cold read: run `ctx unit load` and read the map and the state lines, the scopes in hand and waiting, the findings, and the arrivals. While the context is still full, improve the quality and fix what was missed; the gaps close now, never after compaction.

Why this holds together:

- The record is schema-driven and every write passes one shared logic, so a missing required field, an illegal move, a changed never-field, or a dangling reference is a mechanical refusal rather than a memory test.
- The checks run at fixed points and are cheap: the declaration check and the record check take no model tokens and give the same answer every time.
- An instrument earns trust by failing on the defect it guards. A check that returns the same answer whether or not the failure is present proves nothing, so the instruments are proved against planted defects before they are trusted, and a green run means exactly the classes it checks are clean. It is never a claim that the record is complete.
