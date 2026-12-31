# Modules: the module contract

`ctx` is the engine: discovery, help assembly, dispatch, the run engine, and the hook runner. Modules declare; the engine assembles. A module teaches `ctx` a namespace of verbs, hook points, or stream-compaction filters, and nothing in the engine changes when one is added.

This page is the authoring contract: what to write, where it goes, and how to prove it works. Before you write, run `ctx extension guide [<topic>]` and follow the builtin `authoring` rhythm (`ctx rhythm show authoring`): the guide gives the stance and the no-code patterns, and this page gives the contract's depth. The engine's own behavior (run guards, load paging, the record check, the named reads) lives in `docs/the-engine.md` and [The record](the-record.md); the sections below point there instead of restating it.

## Anatomy

The standard module folder is a directory under `.contexture/modules/` (the workspace modules root) or `.contexture/extensions/modules/` (the extension root, where an extension installs a feature module):

```text
.contexture/modules/<name>/
  module        the manifest: # summary, # version, # command, # hook, # filter and # data-format lines, and a # description block
  laws          the typed-block law fragment the compose reads           (optional)
  data          the module's store declaration (see The data file)      (optional)
  declarations/ the module's container declarations (see Declarations)   (optional)
  config        the module's configuration schema (see The config file)  (optional)
  install       the install program a "# hook: install" line runs       (optional)
  uninstall     the uninstall program a "# hook: uninstall" line runs   (optional)
  help/         a command's help file, named by the command              (optional)
  filter-rules/ a filter's selection rules, named by the filter          (optional)
  scripts/      the verb programs: a manifest command names one
  hooks/        hook programs a "# hook:" line names                     (optional)
  filters/      filter programs a "# filter:" line names                 (optional)
  README.md     off-path maintainer notes; the engine ignores it         (optional)
```

- The directory name is the module name, and its namespace: lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit (a name outside the rule warns at discovery and is skipped, the installer refuses it, and the compose leaves it out).
- The manifest is the engine's declaration: a `# command:` line lists the module in `ctx help` and names a verb; a manifest that declares hooks, filters, a data format, or a configuration owner but no command is legal, silent, and unlisted, and may omit its summary. A malformed manifest (a command without a summary, a `# requires:` line, a duplicate field, an unknown field, or a description block that does not run to the end of the file) warns and is skipped. A `scripts/` directory without a module file warns and is skipped.
- A directory with neither a module file nor `scripts/` (a filter-only or hook-only folder) is legal: silent and unlisted.
- The `laws`, `data`, `declarations/`, `config`, `install`, and `uninstall` files are read by the compose, the storage core, the configuration owner (part of the native engine, the ctx binary), and the extension installer, never by the engine dispatch itself; a module that uses none of them is complete with the manifest and its declarations.
- Declarations are `# key: value` lines in the module manifest, and a command's help is a `help/<command>` file; a filter's selection rules are a `filter-rules/<name>` file. A script's leading comment block declares nothing: the manifest is the only declaration, and a file the manifest does not name is private.
- A declared program is a path relative to the module folder or a bare word on the PATH, and it must be executable (or be the interpreter it names). The engine execs a declared program directly; a file without the executable bit refuses, so the bit is part of the declaration.
- An extension ships this folder as its module part; the extension overlay installs it whole, and the folder is the single source for the engine, the compose, the storage, and the installer.

The builtin `unit`, `lane`, `rhythm`, and `store` modules ship with the base under `.contexture/modules/`; the `run` builtin's filter pack is carried in the binary, silent and unlisted; the storage core at `.contexture/storage/` (including its core `config` schema) is not a module but rides the same payload (the configuration owner, the extension installer and uninstaller, and the driver extension run are part of the engine, the ctx binary); the law sources at `.contexture/laws/` ride it too; a module you add is workspace-owned. See Payload in [The engine](the-engine.md).

### The interface rule

The ctx interface is the only user/agent-facing surface: a module's commands, its manifest summary, and the help it declares. Anything not served through that interface stays module-private inside the module folder, a file the manifest does not declare (the docs module's corpus grammar is the worked case). Agents address the interface, never a file path. There is no standard shared folder for such assets: a module that needs one carries it in its own folder, so the extension root has no `templates/` part, no extension declares one, and an internal asset is never shipped into a shared drawer location.

## Declarations

### The module file

```text
# summary: one line naming the module
# version: 1.0.0
# command: <name> <program> [<arg>...]       one line per command
# hook: <point> [block] <program> [<arg>...]  one line per hook
# filter: <name> <program> [<arg>...]         one line per filter
# data-format: <positive whole number>        the module's data format version
# description:
# The module's preamble: what it is, why it matters, and what it holds.
# A bare # line is a paragraph break; the block runs to the end of the file.
```

The module file is the standard folder's manifest. Its fields and their readers:

| field | grammar | reader |
|---|---|---|
| `# summary:` | one line, required exactly when a `# command:` line stands | the engine: discovery and the `ctx help` listing; the compose for every module with a manifest, listed or not |
| `# version:` | one token of letters, digits, dot, underscore, plus, or hyphen | the module's own version; an extension's install version comes from the extension manifest (below) |
| `# command:` | `<name> <program> [<arg>...]`; repeatable, in file order | the engine: discovery, the verb table, help, and dispatch |
| `# hook:` | `<point> [block] <program> [<arg>...]`; repeatable, in file order | the engine's hook runner, and the installer for `install`, `uninstall`, and `upgrade` |
| `# filter:` | `<name> <program> [<arg>...]`; repeatable, in file order | the run engine, with the filter's rules file |
| `# data-format:` | a positive whole number without a leading zero | migrate's upgrade step |
| `# config:` | the word `owner`; the module ships a `config` schema file beside its manifest | the engine: it answers `ctx <module> config` and lists the verb in the module's help |
| `# description:` | a hash block: the `# description:` line and every `# <text>` line after it, to the end of the file; a bare `#` is a blank line | the compose: the module preamble in the generated law layer |
| `# requires:` | reserved and refused | the reader refuses it; a silently ignored requires is a defect |

- The declaration lines stand before the description block; the description stands last because its block runs to the end of the file. The summary is optional only when the manifest declares no command, and a manifest that declares lines of another kind but no command is never listed.
- A command name follows the verb slug rule (letters, digits, underscore, and dash, starting with a letter or digit); `help` is engine-owned and refused. A filter name holds letters, digits, dot, underscore, and dash, starting with a letter or digit.
- A program holding a slash is a path relative to the module folder, with no leading slash and no empty, dot, or parent segment. A bare word is found on the PATH and must be a declared need of its extension, enforced at install before any write: a word the PATH lacks refuses naming the word, and a word the extension's needs do not declare refuses naming the line to add. `{module}` in an argument is the module folder's absolute path; it belongs in an argument, never in the program.
- A hook point is one of `scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`, `close`, `load-pre`, `load-post`, and `load-end`; `install`, `uninstall`, and `upgrade` are lifecycle names and take no `block`. `scope-in-hand` takes no `block` word either: it is a voice and no veto. The manifest parser refuses any other point name. A point's hook lines run in manifest line order within the module.
- A plain `# comment` never opens with `# <token>:`: that shape is a field, and an unknown field refuses.
- A line is a `#` line or blank (empty, or blanks alone); any other line refuses (`not a # header line`), a text line opening with a blank included, so `ctx _module` and the help file grammar (Verb scripts) read the same summary.
- The private reader `ctx _module <file> validate|summary|version|description|commands|hooks|filters|data-format|config` is the one parser. Discovery calls `validate` on every manifest and skips a malformed one with a warning; the compose calls the field reads and the extension installer validates every module part, so a `# requires:` line refuses wherever the manifest is read. A summary-only manifest stays valid, and a manifest may carry a description with no version line: the ast-doc-graph module carries a summary and a description, and its extension manifest carries the install version.

### The help file

A command's help is `<module>/help/<command>`, written in the help grammar with the key at column 0:

```text
summary: one line the verb table shows
usage: ctx <module> <command> <args>
help: one detail line; repeat for more
help-from: code
subcommand: <name> [text]
usage: ctx <module> <command> <name> <args>
help: a line about the subcommand alone
```

The keys are the help file's own grammar (`summary`, `usage`, `help`, `subcommand`, `help-from`); the engine reads `ctx <module> help <command>` and `ctx <module> <command> -h` from the help file. A `help-from: code` runs the command's declared program once in help mode, with `CTX_HELP=1` and the `CTX_HELP_*` names, bounded at 5 s, and appends its output below the table. A command with no help file renders an empty summary and table; `ctx extension check` names it later. `ctx <module> help --usage [<verb>...]` prints only the declared usage lines, so every command you declare keeps its usage line exact.

### The laws file

A module that contributes law clauses ships a `laws` file beside its manifest: a typed-block fragment in the overlay grammar (`@append @laws`, `@append @subagents`, `@append @git`, and so on). The compose reads every installed module's laws file and merges its clauses under the block keyword; a module with no laws file is valid. The docs module's file carries the docs laws and its layout, boot, and close clauses; the lane module's file carries the lane-isolation subagent clauses; the git module's file, the git extension, carries the `@git` section and the boot ground check. A module contributes to a core generic section or its own artifact, never into a workspace-owned rhythm or another module's framing; its functional instructions never contradict another module's or the core's.

### The law layer and the compose

The agent's laws are one generated layer, assembled from the core law source, the installed modules, and the standalone law parts. The four delivery files are the base loader (`AGENTS.md`), the generated layer (`AGENTS.generated.md`), the workspace overlay (`AGENTS.workspace.md`), and the local overlay (`AGENTS.local.md`).

The core law source is `.contexture/laws/core.md`. It carries the 14-block skeleton in order, `@laws` through `@update`: the general laws, the layout, the boot sequence, the interaction rules, the rhythm contract, the dispatch contract, the refresher, the close and handoff steps, and the update rule. The four record sections (`@record`, `@journal`, `@backlog`, `@query`) are the unit module's own framing; the unit module's laws file also supplies the record clauses under the generic `@refresh`, `@close`, and `@handoff`, and the `sweep-consent` law under `@laws`: the agent runs no sweep that writes (`ctx unit migrate --sweep` or `ctx store check --leftovers --sweep`, with or without `--delete`) without the human's word in the session, the dry run (`--dry-run`), which writes nothing, being the one form it runs without that word; on the leftovers nudge of `ctx unit list` it tells the human what was found, runs and shows the dry run (`ctx unit migrate --sweep --dry-run --all`), and asks whether to move the leftovers into a backup or delete them; the nudge, a plan, or a word from an earlier session is never that word. The loader names only the generic core sections (`@laws`, `@layout`, `@module`, `@boot`, `@interact`, `@rhythms`, `@subagents`, `@refresh`, `@close`, `@handoff`, `@update`); every module adds its own sections, clauses, and duties, so the layer carries more than that list. The git extension's `@append @git` is the custom section after `@update` when the extension is installed.

The merge is keyed by block keyword. A module's clause under an existing keyword appends to that block; a new keyword creates a custom section after the last core block (`@update`), in first-occurrence order. A module's laws fragment may only `@append`; a `@replace` there refuses. Each effective module with a summary contributes one `@module` preamble after the `@layout` block: its summary, its description, and, when the module declares commands or is a builtin (whose commands are the binary's table), the `ctx <module> help` pointer. A module whose installed name differs from its original name (an automatic clash name or an `--as` alias) is framed: the composer writes one indented line under its `@module` header, `(module <installed>, originally <original>)`, and ends every law clause the module contributes in every block with the same parenthetical, so a clause naming the module literally stays connected to its installed name. For a listed module the summary is the same line the engine lists; a commandless module with a summary stays unlisted, still gets its preamble, and carries no help line. A module with no summary contributes no preamble, while its laws still merge and its bytes feed the sources hash.

The effective module set is every module folder holding a manifest: the workspace modules first, then the extension modules, each root in byte order; a colliding extension module is skipped. Discovery is narrower: it lists only a module whose manifest declares a command, so a commandless module composes without appearing in `ctx help`. The compose reads a module's laws file beside its manifest and its manifest fields in the grammar `ctx _module` reads. The standalone law parts are the extension root's `laws/` files and the law fragments the extension installer records in `.contexture/extensions/.state/<extension>.files`; a standalone part carries clauses, never a preamble. The overlays are not inputs to the composition.

`ctx compose [--check]` runs the composer, part of the engine (the native ctx binary): the engine answers the verb itself, before discovery, composing in process, and the extension installer runs the same composition after it changes the installed set. The composer starts no program: it reads the manifests, the reserved names, and the law sources itself. The composer writes `AGENTS.generated.md` at the workspace root, a gitignored file built at install and boot; the base ships the core source, never a tracked generated layer. The header is one deterministic line carrying the core version, the core cksum, and a sources hash over the core source, the extension versions, the module versions and descriptions, and the law fragment bytes; no timestamp; both checksums are POSIX `cksum` values. Two compositions of the same inputs are byte-identical. Every source reads alike in LF and CRLF; the layer is written LF.

`ctx compose` verifies and recomposes. With `--check` it writes nothing, not even scratch, and exits 1 on a stale generated layer; by default it recomposes only when the bytes differ. A symbolic link at the layer's place reads as stale: the default run replaces it with the composed file. It refuses rather than composes a doubtful layer: an edited core (a block missing, extra, or reordered), a fragment carrying `@replace`, a module manifest carrying `# requires:`, a missing or unreadable law fragment, an unreadable overlay or install record, a duplicate law slug across the generated layer and either overlay, and a missing core source. The law slugs are unique across the generated layer and both overlays; the overlays stay separate files, checked, never merged.

The explicit `ctx compose` also repairs the drawer's runtime after a successful default composition when its anchor or any of the seven placed entries is not ready: unix accepts an absolute link to a searchable file or a plain regular searchable anchor with seven searchable entries, and Windows accepts a regular nonempty anchor and seven regular nonempty entries, writing the anchor and entries from the running binary. Record reads and writes need no anchor, since the core file driver is called in process; the anchor and seven entries serve the tools, moves, and hooks started through them. `--check`, help, usage refusals, and failed compositions write no runtime, success stays silent, and a repair failure prints one rc 2 line naming the runtime anchor and remedy. The embedded composition the installers, uninstallers, settle recovery, and migrate call, and `ctx init`'s composer call, stay pure composition.

The loader is the base `AGENTS.md`: its first instruction runs `ctx compose` (compose or verify) and stops on its error line, then loads the generated layer whole, its second instruction naming the generic core sections and stating that every module adds its own sections, clauses, and duties, each duty followed as steps in the framed order with its gates, and that the laws bind, then chains the workspace overlay and the local one. The generated layer is the lean what of the installed modules; the `ctx <module> help` pointers, the law workflows, and the rhythms carry the how. The generated layer sits at the root beside the loader: a standalone repository ignores it with the root-anchored line `/AGENTS.generated.md`, and a deny-by-default workspace keeps it ignored by its `*` line, whitelisting the AGENTS files by name, never with an `AGENTS*.md` glob.

The merger's tests are the vitest `laws` project (`tests/laws/`, `bun run test:laws` from `tests/`): the synthetic fixture, the base-only golden (the base's unit, lane, rhythm, and store modules, no docs), and the planted failures (an edited core, a duplicate slug, a `@replace` fragment, a `requires` line, a missing or unreadable fragment, an unreadable overlay or install record, a stale generated layer, a changed extension version, and a nondeterministic input). It also proves the loader's first instruction, the absent and stale boot behavior, the docs laws and clauses, the lane clauses, the base-only composition, and the installer recompose; the manifest reader's own shapes are the `engine` project's.

### The data file

A module that stores records through the generic storage layer ships a `data` file beside its `module` file: one `field: value` line per field and a line starting with `#` a comment. `key` is required; the namespace is never declared, since it is the module's folder name (its installed module name), so a `namespace:` line refuses as an unknown field naming the fix. `root` (default: the namespace), `fallback_root` (a deprecated root a file store reads after the root and never writes, neither the root nor nested with it; none by default), `suffix` (default: empty; at most 48 bytes, and empty only beside a fixed depth key pattern, one with no `<name...>` placeholder, so one key is never another key's folder: the storage core refuses either declaration rc 1 naming its line), `search` (`flat` or `documents`), `format`, `fields`, `title`, `snippet`, the repeatable `document` rule, and the repeatable `unsearched` line are optional; a data file names no search modes (the configured driver registers them) and no change log (it left the storage contract at contract 4, and contract 6 does not carry it), so a `modes` line or a `changes` line refuses as an unknown field naming the fix. A key pattern carries one `<name>` placeholder per slash-separated segment, and its final segment may be a multi-segment `<name...>` placeholder, so a module's main and deeper keys share one pattern (the unit module's `<unit...>`; the docs module's `<repo>/<path...>`). Every key the module writes meets the storage core's one key and value rule. The storage front door's dispatch checks before any driver runs that each segment opens with a letter or a digit and holds only letters, digits, dot, underscore, and dash, at most 200 bytes a segment and 512 a key, that each key matches the namespace's declared key pattern, that no non-last segment ends with the suffix under a `<name...>` pattern, and that a value is at most 16 MiB; the driver checks under its namespace lock the case-fold and Windows reserved-name rules too.

The reserved `_decl` and `_trace` areas sit at the top of the module's namespace, outside the data file's key pattern. The shared record path admits them through storage's front door, and every list, scan, search, health presence, and leftovers walk hides them. A module never writes them directly: its declaration files under `declarations/` are installed as `_decl` records by the installer, and the shared logic keeps traces under `_trace` on every record write.

Durable data lives only in the store. Whatever a module must still hold after its verb ends is a record of its own namespace, written through `ctx _data`, the private doorway a module's own programs use (The doorway to a module's own data); the configured driver alone holds it, and, when driver extensions are reworked, installing or uninstalling a driver extension moves exactly the store's namespaces, so a file a module keeps anywhere else (the workspace, the drawer, a folder a caller names) stays behind on a driver switch, and under any driver but posix nothing reads it back. Driver extensions are off until the storage move is reworked: a driver extension's install refuses at either record format before any file lands. Outside the store a module writes only scratch: the per-verb root dispatch exports as `CTX_SCRATCH_ROOT`, else the drawer's `.contexture/tmp/`, else the system temp when the drawer cannot hold it; no driver switch carries scratch. Derived data the module rebuilds from code and the store may live outside it (the ast-doc-graph JSON graph store and its cache folder). Upstream, the governance durable write census (`tests/governance/durable-writes.test.ts`) holds the shipped core, the extensions, `install.sh`, and the worked extension to this: a new write outside scratch fails it, naming the file and line, until the census table names the scratch variable it proves or lists the line under its class with a reason.

### Declarations: the module's containers

A module whose records carry declared fields ships one declaration file per container under `declarations/` beside its manifest, named for the container (`declarations/greeting`, `declarations/scope`). The file is the declaration record's stored text: `module`, `parent`, `name`, `description`, `minting`, one `fields` line per field in the field grammar (with the trailing word `never` on a field that never changes), one `moves` line per status move, and the removal rule line `remove` (`"never"`, `"free"`, or absent for retired), then the mechanical fields. A container's records are addressed under their parent record: the unit record at its own name, a scope at `<unit>/scope/<name>`, a lane's journal entry at `<unit>/lane/<lane>/journal/<slug>`. An address is matched from the left against the declarations with container names and ids alternating; an address that fits no declaration refuses; an id is never mistaken for a container's name; two containers inside one parent cannot share a name; and the unit verbs check inside the same turn that the parent record exists. A record name storage refuses is renamed by the one rule [The record](the-record.md) states: every refused character becomes a dash, a leading character that is not a letter or digit becomes `x`, a trailing dot becomes a dash, a Windows reserved base name gets a dash after its base, each segment is capped at 200 bytes and the record name at 484 bytes (shortened as prefix, dash, and the first 12 hex digits of `sha256(original)`), a taken name, a double or a case-fold twin counting as taken, takes the lowest free counter `-2`, `-3`, ... with the plain name first, and an already valid free name returns unchanged. The installer reads and validates every declaration file before any write, writes each as a `_decl/<name>` record (or `_decl/<parent>/<name>` under a parent) in the module's namespace untraced on install and update, replaces a changed one on update, removes a dropped one untraced, and on uninstall keeps the declarations with the kept data or removes them with the data. ctx's own modules' declarations come with ctx and are seeded by `ctx init` and by migration before any of their records; migration also writes a workspace module's declaration. The record grammar, the declaration field order, and the three rules are in [The record](the-record.md).

A declaration's `fields` lines use the field grammar:

```text
text: required block
status: optional line one-of OPEN|PICKED|DROPPED default OPEN
dumped: optional line default today never
```

A write checks the declared fields only, each function's presence and shape (a line value on one line, a block value with a body), list rules, `one-of` values, defaults at birth, and no leftover field. The three rules check at every write: a `never` field never changes after birth; a status field changes only along a listed move, with the move's needed fields and update facts (changed or wrong with its why); the removal rule refuses removal on `remove: "never"`, allows it on `remove: "free"` with the name free again at the version after its last one, and allows it with the name retired on an absent line. The shared logic holds the record as it stood and as it will be and checks every write, the private door's record writes among them; storage's front door keeps the checks of names and shapes.

### The doorway to a module's own data

A module's own programs reach its records through `ctx _data`, the private doorway the engine answers before discovery and names in no help, law, or list, the way `ctx _module` reads a manifest for its author. The caller is the module ctx started the program for: `CTX_MODULE` names it and `CTX_MODULE_DIR` its folder, both exported at dispatch and by every point hook and module part hook, so a program ctx did not start carries neither and is refused, a folder that names another module is refused, and a module that declares no data file is refused naming the file it needs. The namespace is the caller's own, and every call lands at the storage core's storage front door with it, so every gate, the uninstall keep or delete answer, and the storage move cover the drawer unchanged. Nothing of the drawer reaches `ctx help`, the laws, the search, or `ctx store`: the doorway is the extension's own, addressed by the extension alone.

- `ctx _data get <key>...` answers the raw value as the store's get does; `--raw` answers one key's value with its fingerprint on a header line (`fingerprint: <hex>`), so a shell caller needs no decoder; `--fingerprint` answers one line per key, `{"key":"...","fingerprint":"...","value":"..."}`, the value a JSON string or `value_b64` when the bytes are not UTF-8, and an absent key's fingerprint the word `absent`.
- `ctx _data list [<prefix>]`, `scan`, and `search <text>` answer the storage layer's own one line JSON and exit codes; the reserved `_decl` and `_trace` areas are hidden from every listing, scan, and search.
- `ctx _data root` answers the driver's place as the configured driver's `storage.place` method answers it: one compact JSON line carrying the namespace and the folder relative to the workspace, or empty when the driver keeps no files.
- `ctx _data record-get <key> [--json]` answers the stored record bytes of one record, or the removed record's answer when no record stands and a module removes records. The read runs in the caller's namespace.
- `ctx _data record-write` takes the write list whole on standard input and lands it all or nothing. Each item opens at column 0 with `item=record` or `item=remove`. A record item names `container=<container>` (a child as `<parent>/<child>` such as `unit/scope` or `unit/lane/journal`; the container's `<module>/<name>` form is accepted too), `address=<record name>` (its address without the module), an optional `if-version=absent|<N>`, optional `how=<changed|wrong>`, `why=<text>`, `part=<text>`, `unit=<unit>`, `scope=<path>`, then the record's declared fields and its `ref` lines in the record grammar (never a mechanical field). A removal item names `container=`, `address=`, an optional `if-version=`, and a nonempty `reason=`. The shared logic fills times and versions, fills defaults, checks every declaration and move, checks every reference a write adds or changes through its owner's get, checks the version condition, keeps one trace per change in place whose content differs (none on a birth or an equal write), writes the fixed removal record for a module that removes, and builds the driver batch itself, one batch for the whole request with each action's `if-match=`. The answer is one compact JSON object line per item in request order: `{"key","state","version","fingerprint","trace"}`, its `state` one of `created`, `updated`, `removed`, `unchanged`. A refusal prints one line `record.write: error: <message> (<CODE>)`, rc 1 for a semantic refusal or rc 2 for a storage failure, and lands none of the list.

A read of many records splits under a size budget: the keys plus one separator byte each travel in one batched get while they stay within 16 KiB (`GET_ARGV_BUDGET`, the portable bound that keeps the call's argv below the Windows command line limit), and a larger ask is split into ordered chunks each answered whole in place, so the values and any failure keep the asked order.

```text
item=record
container=greeting
address=world
text ::
  hello, world
```

The raw write ops of earlier releases (`put`, `delete`, `batch`, `record-put`, `record-set`, `record-check`, and `fields`) retired: `record-write` carries record writes, and the reads above are the doorway's read set. The doorway holds no lock across calls: a module whose invariant spans several records reads them, writes one list conditioned on the versions it read (`if-version=<N>`), and retries from a fresh read on `ERR_CONFLICT` with a bounded count; a create writes `if-version=absent`. A write through the doorway lands through the shared logic, so the mechanical fields, traces, declaration rules, and reference checks apply to every module alike.

### The config file

A module that exposes workspace settings ships a `config` schema file beside its `module` file and declares `# config: owner` in the manifest, which is what makes the engine answer `ctx <module> config`; a storage driver extension may also declare `storage/drivers/<name>/config`, whose keys merge into the `storage` schema namespace beside `base/.contexture/storage/config`:

```text
# optional comment
timeout: optional integer min 1 max 300 default 10
  Maximum seconds before search stops a module search.
mode: optional string one-of fast|balanced|thorough default balanced
  Selects execution mode.
database: optional path
  Database path for a storage driver.
```

- **Namespace derivation**: a `config` file never declares `namespace:` (an explicit `namespace:` line refuses rc 1 as a malformed schema; an unreadable schema file refuses rc 2). A module's namespace is its installed directory name, so installing a module under `--as=<module>=<alias>` automatically scopes both its schema and its effective keys to `<alias>.*` without colliding with another install of the same module. Core builtins (`storage` and `search`) reserve their namespaces (`storage` schema merges `base/.contexture/storage/config` with installed driver `config` files).
- **Schema grammar**: each key header stands at column 0 as `<local_key>: <required|optional> <type> [constraints] [default <value>]`, followed by one or more 2-space indented description lines (an optional leading `description: ` prefix is stripped). Local keys match `^[a-z][a-z0-9_-]*$` (never `extension.*` or dotted keys), and duplicate keys refuse rc 1 (an unreadable schema file refuses rc 2).
- **Types and constraints**: `string` (optional `one-of a|b|...`), `integer` (optional `min <N>` and/or `max <N>`), `boolean` (`true` or `false`), and `path` (non-empty path string). A `required` key cannot carry `default`; a `default` value must satisfy its type, bounds, and `one-of` set.
- **The declared owner verb**: the engine answers `ctx <module> config` over the schema: `load`, `get <key>`, `set <key> <value>`, `unset <key>`, `schema`, and the help forms (`ctx <module> help config [<subcommand>]` and a sole `--help` or `-h`). The verb is the native configuration owner's (part of the engine, the ctx binary), answered before any module program runs, so a module with no code serves it; a listed module's help lists the config verb, and a commandless module stays out of `ctx <module> help` while `ctx <module> help config` prints the verb's table. Keys take their local names without a namespace prefix, the namespace is the installed name (an alias included), and every write is validated against the effective schema and lands in `.contexture/config` atomically under `.contexture/tmp/locks/config.lock`.
- **Refusals**: a `# config: owner` line without its `config` file refuses at the line (`the config line needs a config schema file beside the manifest`), and the line beside a declared `# command: config` refuses at the line (`a module declaring # config: owner cannot declare a config command`). The engine owns the config verb, so a module that wants its own config command declares the command and no config line; a module without the line answers no config verb.
- **Read-only inspection**: `ctx config` (`load`, `get`, `schema`) is read-only and assembles effective values across core and discovered modules (`load` omits unset keys without defaults and excludes `extension.*`); `ctx store config`, `ctx search config`, and `ctx run config` are the same owner verb over the `storage`, `search`, and `run` namespaces.
- **Port from v0.85.0**: v0.85.0's module config verb was a script sourcing `config_owner_verb` from `config-lib`, which the native engine retired; that verb now dies `config_owner_verb: not found`. The port is the manifest line: keep the `config` schema file, add `# config: owner`, and delete the script verb. `ctx migrate` refuses the plan while such a script sits in a workspace module outside the four builtins, naming the module, the script, and this port, until the module is ported or disabled by name.

### The extension manifest

Every extension carries a `manifest` at its root, beside `README.md` and `tests/`: the extension's declaration, separate from the module folder's `module`. The grammar is `# <field>: <value>` header lines:

```text
# summary: one line naming the extension
# version: 1.0.0
# kind: feature|driver
# part: <type> <path>              one line per part; at least one
# driver: <name>                   required exactly when kind is driver
# format: <positive whole number>  required exactly when kind is driver: the storage format version
# os: <token>...                   optional: macos, linux, windows; absent means every host
# needs: <program> [<range>] [(<version flag>)]   repeatable; a program on the PATH
# probe: <program>                 one program, a path from the extension source root or a PATH word
# binary: <installed path> <platform> <file>   repeatable; a ready made program
# container: <name> <declaration file>         repeatable; a store container the extension owns
# requires: ...                    reserved; refused
```

- The extension version is the install version: the installer, a re-install (upgrade), and the generated law hash read it. The module file's `# version:` is the module's own version and is not the extension version; a single-module extension whose module file carries a version line holds the same value in both places (a module file without one is exempt), but the extension manifest is authoritative. A release that changes the extension's payload (its `.contexture` tree, plus any extension-root file a part hook applies at install) bumps the extension version by the version rule, and a single-module extension moves its module file's version with it; the governance `plugin-versions` check reads red until both move, its lockstep case comparing the module file with the manifest (`docs/extensions.md`, Kinds and parts).
- The two kinds: `feature` (no driver; any non-driver parts, including a module-less extension) and `driver` (a storage-driver extension: exactly one `driver` part, a `# driver:` name, and a `# format:` storage format version). Driver extensions are off until the storage move is reworked: a driver extension's install refuses up front at either record format before any file lands, `ctx migrate` and its dry run refuse in a workspace whose configured driver is a driver extension's, and a driver extension's uninstall at record format 2 refuses before the storage moving freeze is taken, each rc 1 `ERR_INVALID_TRANSITION` with one plain line. A feature extension may be a module extension or carry only rhythms, filters, hooks, or a law fragment. A driver extension carries no module part (the reader refuses one, since its install and uninstall move the record) and ships no module file.
- A `# part:` line names a part type and the path it installs, relative to the extension's `.contexture/extensions/` tree (the extension's source mirrors that tree). The types are `module`, `driver`, `laws`, `rhythms`, `hooks`, and `filters`. A module part is one folder under `modules/`; a driver part is `storage/drivers/<driver>`; a rhythms part is under `rhythms/`; a laws part is a law-fragment file or a folder of fragments. The installer overlays only the declared parts and refuses a payload file outside them, so the manifest is the install's coverage declaration, not a comment. A `templates` part is not a type: an internal asset rides in its module (see The interface rule).
- The module file stays the manifest for a module extension: the extension manifest declares the extension, the module's manifest declares the module. A module-less extension has the extension manifest and no module file.
- Host needs are manifest lines, checked by the installer before any write and answered by `ctx extension search`, `ctx extension catalog`, and `ctx extension info`. `# os:` lists the platform tokens the extension supports (`macos`, `linux`, `windows`; a line listing any other token refuses); absent means every host, and a host outside the list refuses naming the host and the list. `# needs: <program> [<range>] [(<version flag>)]` repeats, one program on the PATH each, with an optional approved range (`>=1.22`, `>1.22`, `<=1.22`, `<1.22`, or `=1.22` over dotted numeric segments; a missing segment reads 0) and the version flag that asks the program for it (`--version`, `version`, and so on; the flag stands last and a ranged need declares it, except `ctx`), as in `# needs: go >=1.22 (version)`. A version is read only when a range is declared, only from an rc 0 answer, under a five second bound with stdin from the null device, its first dotted numeric run compared (so `go version go1.22.3` reads 1.22.3); an absent program, a failed answer, or a missing version refuses the install naming the need and what the machine has. `needs: ctx <range>` compares the running binary's own version, never a PATH lookup. The search, catalog, and info answers resolve every need without running a declared probe: an extension's probe reads not run unless `--probe` opts in on the human's go, `--no-probe` is the explicit skip, and install still runs the feature probe. After these checks and before any write, the installer reads every module part's command, hook, and filter lines: a bare program word must be among the declared needs, so a word the extension forgot refuses naming the word and the needs line to add, and a declared word the machine lacks refuses here as an unmet need.
- The installer's own source tools are separate from an extension's needs: a git URL, a GitHub source, or a configured catalog repository runs the machine's `git`; an archive downloads with `curl`, else `wget`, and extracts with `tar` (a `.zip` with `unzip`, else `tar`). A missing tool refuses the install rc 2 naming it before any workspace write, so these are ctx's needs and an extension never declares them. The fetched source lands in the per machine extension cache (the OS cache folder, overridden by `CTX_CACHE`, never a `.contexture` folder; the core law's `workspace-confinement` names it as ctx's one write outside the workspace), keyed by the source and the exact commit or sha256, so a bare install reproduces a pin from it. The cache is also where an update reads the installed copy's declarations for its changed set, and it has no eviction or size bound today.
- `# probe: <program>` declares the extension's readiness probe, one program in any language (a path relative to the extension source root, or a PATH word), run at install, and in search, catalog, and info only on an explicit `--probe`, with stdin from the null device and no tag. It answers `0` ready, `1` unmet, `3` partial, and any other code an error: a feature extension's install refuses on 1 and installs on 3 with a warning naming the partial line; a driver extension's run refuses on 1 and 3 alike (its install moves the record, and driver extensions are off until the storage move is reworked). An extension declaring no probe reads ready. The old `hooks/probe` file is not a discovery path: only the declared line runs.
- `# binary: <installed path> <platform> <file>` declares a ready made program, one line per released platform. The installed path is relative to `.contexture/extensions/`, inside a declared module part (`modules/<module>/bin/tool`); the file is relative to the extension source root and outside that tree (`dist/tool-apple`), so the overlay copies no platform's file. The platform token is the release target triple, the same word the release asset uses:

  | platform token | the release asset |
  |---|---|
  | `aarch64-apple-darwin` | macOS arm64 |
  | `x86_64-apple-darwin` | macOS x86_64 |
  | `x86_64-unknown-linux-musl` | Linux x86_64, static |
  | `aarch64-unknown-linux-musl` | Linux arm64, static |
  | `x86_64-pc-windows-msvc` | Windows x86_64 |
  | `aarch64-pc-windows-msvc` | Windows arm64 |

  The installer matches the running machine's triple and copies that file with mode 755, so a source that lost the executable bit still runs; a test alone may set `CTX_PLATFORM` to another token, which no extension program reads. No line matching the machine refuses the whole install before any write, naming every platform the extension ships; a matching file absent from the extension source root refuses naming the file; an installed path colliding with a payload file refuses naming both. An `--as` alias moves the module folder, and the installer moves the installed binary with it, so the command, hook, or filter line keeps naming the file relative to the module folder. The installed binary stays machine local: the installer writes a root-anchored line for it into `.contexture/extensions/.gitignore` (the line `/<installed path>`), so a drawer tracked in git never carries it, and a fresh clone's bare install copies the clone machine's own file from the extension's source (a folder source or the cache). The uninstall removes the installed file, its record line, and its ignore line (a file changed after install is preserved and keeps its line). Build the Linux files static (musl): a glibc binary cannot run on Alpine or another busybox host.
- A driver extension (the catalog ships none; the test suite's fixture driver extension is the worked one, a thin second driver that runs the product file driver under another name at another place) declares its driver name (`fixture`) and its storage format version (`1`), not a module: it ships no module file, so `ctx help` never lists a driver as a module; its driver part installs at `storage/drivers/<name>` (and covers an optional `config` schema file inside that folder, merged into `storage`, whose keys its install takes as `--driver-config=<key>=<value>`, and the optional driver hooks `hooks/prepare`, `finish`, and `cleanup`). Driver extensions are off until the storage move is reworked: a driver extension's install refuses up front at either record format before any file lands, `ctx migrate` and its dry run refuse in a workspace whose configured driver is a driver extension's, naming the way out (`ctx extension uninstall <extension>` with the ctx that installed it, before the update), and a driver extension's uninstall at record format 2 refuses before the storage moving freeze is taken, each rc 1 `ERR_INVALID_TRANSITION` with one plain line. When reworked, installing the extension moves the record from posix into the driver and sets `storage.driver: <name>`, which resolves it through the extension tier, and uninstalling it moves the record back into posix (docs/the-engine.md, Moving a record between backends). A driver reaches a workspace only this way: the storage front door calls the core posix driver in process by name with no placed file and no base mirror consulted, and finds any other driver at the extension root alone, so a workspace's own driver ships as a driver extension and installs from its extension source root path, and `storage.driver` is the installer's to write (`ctx store config` refuses a hand switch). A missing or non-executable extension driver refuses rc 2 `ERR_DRIVER_NOT_FOUND` naming the driver and no drawer path; posix `require` and `has` write no verdict and keep the nominal drawer path in `resolve` and `check` without touching it. The extension name may differ from the driver name: extension `storage-fixture` declares driver `fixture`. The driver's own `capability` answer carries its descriptor version (`6.0.0`) and contract 6 card (the six store names, `exact` first with optional faster modes after it, and the optional tokens), and its own methods answer the plain facts of `storage.health`, `storage.healths`, and `storage.place` beside the card's six names and optional tokens; the extension version and the storage format version are separate.
- The four version lines are distinct: the extension version (this manifest's `# version:`: install, upgrade, the generated law hash), the storage format version (a driver extension manifest's `# format:`: the shape of the data the driver stores, such as a database's `user_version`; the manifest is never installed, so a driver that checks its format holds the same number as its own constant and a test keeps the two equal), the driver descriptor version (the driver's `capability`, `6.0.0` at contract 6, never checked), and the storage contract (`6` today): the store-only card that describes a driver's nature and posix exactly, the six store names with `exact` first and optional driver-registered faster modes after it, with the key pattern, declaration validation, exact search, and health verdict above the driver at the storage front door, the driver's own `storage.place` and `storage.healths` methods beside `storage.health` and outside the six names and optional tokens, the key predicate above the driver knowing the reserved `_decl` and `_trace` areas, and the record's rules in the unit module over the storage layer.
- The private reader `ctx _package <manifest> validate|summary|version|kind|parts|driver|format|category|pitch|when|os|needs|probe|binaries|tags|description` is the one parser (the engine answers it, and the installer, the extension list, catalog, and info read every manifest through the same reader); a manifest's lines read alike in LF and CRLF; the installer refuses an extension without a manifest and a malformed one, and `ctx extension info` prints a driver extension's `format:` line (`format` in its JSON, null for a feature extension). The reader refuses an unknown field, a duplicate field or part path, a bad part type or path, a feature/driver mismatch, a `# format:` line that is empty, zero, or anything but a positive whole number without a leading zero, a repeated one, one missing from a driver extension or present on a feature extension (each naming its line, as a `# driver:` line refuses), a module part in a driver extension, a `# binary:` path that is absolute, escapes the extension tree or the extension source root, names `.state`, carries an empty or dot segment, or lies outside a declared module part, a binary whose platform is not one of the six release triples, a duplicate binary line for one installed path on one platform, a `# container:` line whose name breaks the container name rule, and a `# requires:` line.

The shipped catalog's shapes: `docs-discipline` (a module with its laws and declarations inside it, plus rhythms), `ast-doc-graph` (a module), `toolchain-filters` (a module declaring five filters and no command, silent and unlisted), `starter-rhythms` (rhythms only), and `git` (a module with its laws, no verbs, and one `close` hook line running `git worktree list --porcelain` as a voice and no veto).

### The install and uninstall lifecycle hooks

A module may declare `# hook: install <program>` and `# hook: uninstall <program>` in its manifest: lifecycle hooks that own the module's work beyond the file overlay. They are declared programs, never verbs, and the engine never runs them at a point. A hook or a verb that runs its own module's verbs reaches them by the module's folder name, the installed name (a part hook's own folder, a hook's folder's parent, or for a verb the folder dispatch exports as `CTX_MODULE_DIR`), never by a literal, so an install under an alias runs it unchanged.

An extension is the extension-root overlay: its source mirrors `.contexture/extensions/` (the module folders, the driver folders, the rhythms), and its root carries the `manifest`, the README, the tests, and its reference material (the root overlay fragments and reference copies are never copied, though a part hook may apply an extension-root file; a module-owned asset rides inside its module folder). `ctx extension install <extension>` (a catalog name, a git URL, a GitHub source, an archive URL, or a folder path) runs the core's private extension installer, only on the human's explicit go at the act, which the verb never checks. Before any write the declarations print (commands, hooked events, filtered commands, needs, binaries, containers), and a re-install or update adds the changed set; the command is the go. The order:

1. read the extension `manifest` (a missing or malformed one refuses), check the `# os:` line and every `# needs:` line against this host (an unmet one refuses naming the need and what the machine has), read every module part's declared command, hook, and filter lines and refuse a bare program word the PATH lacks or the extension's needs do not declare (naming the word and the line to add), validate every module part's declaration files and each `containers/<name>` declaration file the manifest names, and refuse the collision classes before writing anything: a module name clash is not one (the newcomer is renamed automatically); the classes that refuse are a payload path outside `.contexture/extensions/`, a core path, an existing non-recorded file, a file another extension recorded, a storage root another installed module resolves to, kept data holds, or two modules of the extension share (an alias moves a module's root to the alias, so the refusal names `--as=<module>=<name>`), a re-install that would leave an installed module's data undeclared while it holds a key (an `--as` moving it, a version dropping it or its `data` file: uninstall with an answer first; a version that moves a staying module's storage root is not refused, so an extension moving its own root guards that move itself as the docs install hook does), a module data file the storage core cannot read, since its root cannot be checked, a driver name against the core `posix` driver, a module name outside the module name rule, a malformed module manifest, a payload path that escapes or targets `.state`, a declared program missing or without its executable bit, a store container declaration whose name breaks the container name rule, and a declaration file nested below `declarations/`.
2. overlay every declared part into `.contexture/extensions/`, a module under the alias `--as=<module>=<alias>` names when given (its files land under `modules/<alias>/`, and its laws, hooks, namespace, and storage root take the alias, since a root its data file declares applies only under its own name), and copy the matching `# binary:` file to its installed path with mode 755, an alias moving it with its module; after the moves the installer writes each installed binary's root-anchored line into `.contexture/extensions/.gitignore`.
3. record every installed path with its mode and checksum under `.contexture/extensions/.state/<extension>.files` (the binary files included, so the uninstall removes them and a re-install is whole), plus a `law` line per installed law fragment (the compose's input), a `module <installed name> <original name>` line per installed module, and the extension, version, kind, and driver lines, with a `format <n>` line after the driver line for a driver extension; the record is written LF, and a record or a kept declaration's origin of CRLF lines reads as its LF form.
4. write the records the installer owns, untraced like the declarations it writes: each module part's `declarations/<name>` files as `_decl` declaration records in the module's namespace, each rhythm file the extension ships as a record of the rhythm module's container keyed `<extension>/<name>`, and each store container a `# container:` line declares with the extension as owner (its declaration record and owner line).
5. run every installed module folder's declared `# hook: install` lines in manifest line order, modules in name order, after the overlay and the record.
6. recompose the generated law layer: every extension version and law fragment feeds its sources hash; a compose refusal surfaces loudly (the overlay and its record are in place, the law layer stale).

A driver extension carries no module part, so it never meets these part hooks; its install and uninstall move the record between posix and its driver instead, under the human's old copy answer and with the driver's own `prepare`, `finish`, and `cleanup` hooks inside its driver part, a failure through the move's check unwinding the whole run, files included (docs/the-engine.md, Moving a record between backends). Driver extensions are off until the storage move is reworked: a driver extension's install refuses up front at either record format, `ctx migrate` and its dry run refuse in a workspace whose configured driver is a driver extension's, and a driver extension's uninstall at record format 2 refuses before the storage moving freeze is taken, each rc 1 `ERR_INVALID_TRANSITION` with one plain line.

Two extensions may carry a module of one name: the second install renames the newcomer `<extension>-<module>`, within the module name rule, says the chosen name, and records it, while the module already installed keeps its name, folder, commands, and refs; `ctx extension install <extension> --as=<module>=<name>` still overrides it (repeatable, one per module). When the automatic name breaks the module name rule or is already taken, the install refuses naming `--as=<module>=<name>` instead. A module's folder, commands, data namespace, and refs follow its installed name. Since a module's namespace is its folder's name and its scripts name no namespace, an aliased module needs no change to its code (and its `config` schema automatically scopes to `<alias>.*`), and `ctx <alias> <verb>` runs it. Every install also writes the extension's line into the workspace configuration (`.contexture/config`) through the configuration owner's locked writer (`config.lock`), `extension.<name>: <source> [--as=<module>=<alias>]...` (an automatic clash name rides as the same `--as=<original>=<installed>` flag, so a fresh clone's bare install reproduces it), the intent beside the install record as a manifest beside its lockfile, and the uninstall removes it; a bare `ctx extension install` installs every declared extension the record lacks, each with its declared flags, but the driver extensions, each left out with one line naming it since driver extensions are off until the storage move is reworked and their install refuses at either record format, so a fresh clone reproduces its feature installs with one act (a configuration line is never a go: boot never installs from it, the bare install is itself the act the human approves; `ctx config load` excludes `extension.*`, which `ctx extension list` inspects).

The uninstall (`ctx extension uninstall <extension> [--keep-data|--delete-data]`, on the same go) first settles what happens to the extension's data. Each installed module that ships a `data` file, and each namespace the extension kept at an earlier uninstall, is counted through the configured driver; one that holds a key (or whose count fails) needs the human's answer before anything runs: `--keep-data` or `--delete-data` gives it ahead, a terminal (stdin and stderr both terminals) is asked once and re-asked on an unknown answer, and a run with no terminal (an agent's, or any run under `ctx run`) refuses rc 1 with one line naming the extension, each namespace with its record count, and both flags, writing nothing, so the agent relays the question and never picks the answer. An empty namespace is neither asked about nor kept, and either flag on an extension with no data changes nothing. Then the stashed extension `uninstall` hook runs, then every installed module folder's declared `# hook: uninstall` lines in manifest line order in ascending installed name order (so the order is last in, first out only between the two levels: the install runs the module hooks before the extension hook). Then the answer acts while each module's own `data` file still declares its namespace: keep retains each data carrying module's declaration (a byte copy of its `data` file, a changed one included and reported, beside its origin: the extension, its version, and the installed and original names) in the install record area under its installed name, with its shipped `_decl` records kept in place; delete removes each listed data record of the namespace through the configured driver in bounded batches, its shipped `_decl` declaration records included, and leaves the namespace's `_trace` records in place, the removal records included: a later install writes its records anew at birth, a removed name stays retired under a container whose declaration carries no `remove` line or `remove: never`, and a container declaring `remove: free` lets the removal record give way in that write, at the version after its last one; a delete that fails stops the uninstall rc 2 naming the namespace and the records deleted so far, with no file and no record removed, so a rerun finishes. Then the recorded overlay files go, the extension's rhythm records are removed untraced whatever the answer, and the generation recomposes.

Kept data returns with its extension: installing the same extension again installs each kept module under the name it was kept under (its alias restored, as a re-install keeps a recorded alias), takes the kept declaration back in the same install (a failed install leaves it in place), restores on its install record the data format the kept record carries (a kept record written before formats were carried is data format 1 when the incoming version raises above 1 with an upgrade hook, so `ctx migrate` sees the rise and runs the upgrade hook), and the module's verbs read the kept records; an `--as` naming another name for it refuses naming the kept one, and so does a version whose returning module carries no `data` file or stores under other roots than the kept declaration's (so its verbs could never read the kept keys), naming the version that kept it and the delete by name; a kept declaration the storage core cannot read is no such case, and the return repairs it: it is the one repair, since such a declaration lists no key, so `--delete-data` by name stops rc 2 naming it, and so does another data extension's install. `ctx extension list` prints one line per kept namespace (the extension that kept it, its key count, and the two ways forward), and `ctx extension uninstall <extension> --delete-data` deletes the kept data of an extension that is no longer installed by its name (`--keep-data` there changes nothing). Module verbs never reach kept data: no module folder holds it, so the doorway's identity check never answers its namespace, and only the storage core and the uninstaller name it, through the storage front door.

A hook runs from the workspace root with stdin the null device and `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT` (empty when the uninstall names the extension alone), and `CTX_EXTENSION_VERSION` exported, plus its own module's tag for a module part hook: `CTX_MODULE`, the module's installed name (the alias under `--as`), and `CTX_MODULE_DIR`, its installed folder, each overwriting what the caller of `ctx extension` exported; a declared lifecycle hook runs its program directly, in any language, and an extension's `hooks/install`, its stashed `hooks/uninstall`, and a driver's hooks are found by presence and run directly when executable, by sh otherwise. The extension's own hooks (`hooks/install`, the stashed `hooks/uninstall`, the readiness probe) and a driver extension's driver hooks carry no tag: `CTX_MODULE` and `CTX_MODULE_DIR` are removed, never inherited, and `CTX_EXTENSION_NAME` is their identity. None of them holds another hook kind's variable or `ctx extension`'s private answers: `CTX_DIR`, `CTX_HOOK_POINT`, `CTX_SCRATCH_ROOT`, `CTX_PACKAGE_AS`, `CTX_PACKAGE_DATA`, `CTX_PACKAGE_OLD`, and `CTX_PACKAGE_DRIVER_CONFIG` are removed, and so is `CTX_PLATFORM`, the install's test seam, and so are `CTX_DRIVER`, `CTX_DRIVER_DIRECTION`, `CTX_DRIVER_OLD_COPY`, and `CTX_DRIVER_BACKUP` but on a driver hook, which sets its own (Hooks below holds every hook kind's environment). rc 0 is success, any other exit fails the install or uninstall, and a hook that cannot run fails loudly rather than skipping.

### Verb scripts

A verb is declared by a `# command: <name> <program> [<arg>...]` line in the module manifest, described by its `help/<name>` file (The help file), and its program runs with the fixed arguments first and the caller's after. The verb table lists the commands in manifest line order, and a module whose manifest declares no command is never listed.

The help grammar, which the `help/<command>` file carries:

| line | meaning |
|---|---|
| `summary: <line>` | the one line the verb table and the verb's own head show |
| `usage: <line>` | one usage line in `ctx <module> help <verb>`; repeatable |
| `help: <line>` | one detail line in `ctx <module> help <verb>`; repeatable |
| `help-from: code` | optional: the verb computes more help in help mode, appended below the table |
| `subcommand: <name> [text]` | opens a section: the `usage:` and `help:` lines after it are that subcommand's, until the next section; repeatable |

A verb that takes a subcommand as its first argument declares each one as a section. The lines before the first section are the verb's; a section's name follows the slug rule (letters, digits, underscore, and dash, starting with a letter or digit), and its optional text is the one line the verb's subcommands table shows (without one, the table shows the section's first usage line). A section's usage lines spell the whole command:

```text
summary: note operations (add, update)
usage: ctx <name> note <subcommand> <unit> [args...]
help: a line about every subcommand
subcommand: add record a note
usage: ctx <name> note add <unit> --what="..."
help: a line about add alone
subcommand: update correct a note's about scope
usage: ctx <name> note update <unit> <note> --part=about --set=... --changed="..."
```

A duplicate section (the first wins), a section named `help` (help is never a subcommand), a name breaking the slug rule, and a `help-from:` line inside a section (the verb's declaration serves every section) are ignored with one stderr line each, printed when the help renders or the subcommand is checked, never at discovery.

A file the manifest does not declare is private. Discovery ignores it and it never appears in help. Private files are how a module hides its implementation (see Wrappers). `help` is engine-owned: a command cannot be named `help`, and a verb carries no help handler of its own, since the engine answers a sole `--help` or `-h` after it and after each subcommand it declares.

A verb whose help is not fixed declares `help-from: code` in its help file and guards its help mode as its first statement after its function definitions, before any argument parsing or write. The engine runs the declared program in a process group of its own, with no argument, stdin from `/dev/null`, the workspace root as working folder, the dispatch exports and the module's installed name as `CTX_MODULE`, its own scratch root, and `CTX_HELP=1` with `CTX_HELP_MODULE`, `CTX_HELP_VERB`, and `CTX_HELP_SUB`. The contract of help mode: read no argument and no stdin, print the help on stdout only, write nothing (no record, store, corpus, or file write outside the scratch root, no hook point fired), leave no process behind, and return within 5 s. The storage front door refuses every mutating store method while `CTX_HELP=1`; a write that never reaches it is bound by the contract alone. Keep the summary, usage, and help lines: they head the output and stand alone when the hook fails (a nonzero exit, no exit status, or the bound warns once on stderr; an exit 0 with empty stdout adds nothing). Any other `help-from` value is ignored with a warning at help time, never at discovery.

### Hook files

A hook is declared by a `# hook: <point> [block] <program> [<arg>...]` line in the module manifest, repeatable and run in manifest line order within the module; `block` right after the point makes a failure stop the point, and `install`, `uninstall`, and `upgrade` are lifecycle names the installer or migrate runs (the first two today, `upgrade` at migration). The eight points are named under Hooks. A module that declares no hook line runs no hook at that point.

### Filters

A filter is declared in the module manifest and its selection rules live in `filter-rules/<name>`; see Filters.

## Engine assembly

- Discovery roots: `.contexture/modules/` and `.contexture/extensions/modules/`. The workspace modules list first, then the extension modules, each root in byte order; an absent extension root is silent. The lookup finds the nearest `.contexture` folder holding the workspace configuration, walking up from the working folder, so `ctx` works from any directory below the workspace root.
- An extension module whose name collides with a workspace module, a builtin (`unit`, `run`), or a reserved name is warned and skipped: the engine never shadows silently. The extension installer renames a clashing newcomer instead, so an installed extension never meets it.
- `ctx help` lists every module that declares a command, with its summary.
- `ctx <module>` prints the module's help at rc0. `ctx <module> help` prints the verb table; `ctx <module> help <verb>` prints that verb's summary, usage lines, and help lines, then, for a verb declaring sections, its subcommands table and the line `detail: ctx <module> help <verb> <subcommand>`, then a declared hook's help mode output after one empty line.
- `ctx <module> help <verb> <sub>` prints the section's table: the first line `ctx <module> <verb> <sub>`, followed by `: <text>` when the section carries text, then its usage and help lines, then the hook's output run with `CTX_HELP_SUB=<sub>`; a name no section declares refuses rc 1 with the verb table on stderr.
- `ctx <module> help --usage [<verb>...]` prints only the declared usage lines from the same help definitions: a `usage:` header, then two-space indented lines, the named verbs in argument order or every module verb in table order when none, each verb's declared subcommand usage lines after it, without summaries, help prose, or a `help-from` hook; an unknown named verb refuses rc 1 with the unknown verb line and module table on stderr like `ctx <module> help <verb>`.
- After any verb, awk or shell, a sole `--help` or `-h` prints the same bytes as `ctx <module> help <verb>` on stdout rc 0, and the verb never runs in its normal mode; `--help` or `-h` followed by anything refuses rc 1 with one line naming the sole form; a help flag further along reaches the verb, and a bare `help` after a verb is its slot's value. The same holds directly after a declared subcommand: a sole `--help` or `-h` prints the bytes of `ctx <module> help <verb> <sub>`. A verb whose help file carries only its summary prints that line; nothing is refused or warned at discovery.
- `ctx help --all` prints the top summary plus every module's block.
- A duplicate command name inside one manifest refuses at the manifest reader.
- Reserved names cannot be module names: the unit verb set, plus `run`, `hooks`, `compose`, `extension`, `search`, and `config`, plus the retired record verbs (`append`, `amend`, `query`, `flip`, `drop`, and `next`), a static list in the engine so a retired name stays unclaimed and a call to it prints its replacement. A directory carrying one is refused at discovery with a warning and never listed; the builtin `unit`, `run`, `lane`, `rhythm`, and `store` directories are exempt.
- Help is engine-owned: no module ships a help script.

## Dispatch

```text
ctx <module> <verb> [args...]
```

- The engine validates the verb before exec. An unknown verb exits rc1 and prints the module help on stderr; an unknown module name exits rc1 too.
- For a verb that declares subcommands, the engine checks the first argument before exec when it does not start with a dash: a word no section declares, `help` among them, exits rc1 with one stderr line and the verb's help on stderr. A dash first argument (flags before the subcommand) and an absent subcommand reach the verb as they are.
- The engine chdirs to the workspace root before exec.
- The verb process receives:

| variable | value |
|---|---|
| `CTX_ROOT` | the workspace root |
| `CTX_MODULE_DIR` | the module's directory |
| `CTX_MODULE` | the module's installed name (the alias under `--as`), set on every dispatch so a verb never inherits a caller's tag |
| `CTX_BIN` | the engine: the drawer's entry when present, else the running ctx binary |
| `LC_ALL` | `C` |
| `CTX_SCRATCH_ROOT` | the verb's own scratch root under the drawer's scratch folder (not made; `--diagnose` names none) |

- Arguments, stdin/stdout/stderr, and the exit code pass through unchanged.
- Modules carry no dispatch code. `scripts/<verb>` is a plain executable; running it directly behaves the same, except that hooks fire only through the engine. On Windows the engine runs it by its first line: a `#!` line through its interpreter (`/usr/bin/env prog` takes prog, one trailing CR stripped so a CRLF checkout resolves), a file with no `#!` through sh, and an MZ file and a `.exe`, `.com`, `.cmd`, or `.bat` directly; the POSIX tools (sh, bash, awk, gawk, sed, and env) come from the Git for Windows root first, then PATH with PATHEXT, and an interpreter found nowhere answers rc 127 with `ctx: <script>: interpreter <name> not found (Git for Windows provides sh, bash, and awk)`. A hook, a module part hook, and a filter's program run by the same rules.

## Hooks

A hook is declared by a `# hook: <point> [block] <program> [<arg>...]` line in a module manifest. The engine runs the declared hooks implicitly when that point fires (there is no `ctx hooks` verb to call, and `hooks` is a reserved name). The workspace modules' hooks run first (name order), then the extension modules' (name order).

Eight points ship:

| point | fires |
|---|---|
| `scope-in-hand` | after the write lands when a scope is begun in hand, turned to, or turned in hand by ctx itself (a plan edit, including the tick-taking scope update, a part begun in it, a finding settled in it, a delegate from it); a no-block voice; a waiting scope concluded directly fires `scope-concluded` alone |
| `scope-concluded` | after `ctx unit scope conclude` lands and its answer prints |
| `scope-dropped` | after `ctx unit scope drop` lands and its answer prints |
| `scope-reopened` | after `ctx unit scope reopen` lands and its answer prints |
| `close` | after `ctx unit close` lands and its answer prints; the git extension's one close hook line lists the worktrees as a voice and no veto |
| `load-pre` | in the main and lane load, before the page's banner prints, on every page |
| `load-post` | in the main and lane load, after the page's banner prints, before the map and body |
| `load-end` | in the main and lane load, once, on the last page, after the page body and the final load-complete line |

Boot is not a point. The refs form of `ctx unit load` fires no load hooks. A lane's report landing fires no hook point, and the `--rhythm` stamp flag fires no hook point. The docs module ships two handlers on these points: `scope-in-hand` nudges a unit's scopes in hand as work begins, and `load-end` nudges the unit at the session load's end; the points are the unit module's, and a workspace without the docs module fires them silently.

Every hook runs with:

- cwd at the workspace root, and the caller's stdin, stdout, and stderr;
- its own identity, overwriting whatever the firing verb or the caller of `ctx _hooks` exported: `CTX_ROOT` (the workspace root), `CTX_BIN` (the engine: the drawer's entry when present, else the running ctx binary), `LC_ALL=C`, `CTX_MODULE` (its module's installed name, the alias under `--as`), and `CTX_MODULE_DIR` (its module's folder), so another module's load-end hook fired by `ctx unit load` sees its own module, never the unit module's;
- `CTX_SCRATCH_ROOT`: the firing verb's per verb scratch root, which the verb removes as its own; a direct run of the runner, or a caller whose exported value names no verb root under this workspace's scratch folder, gets one of its own, removed after the hooks ran;
- `CTX_HOOK_POINT` naming the point;
- none of another hook kind's variables: `CTX_DIR`, the extension hooks' `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT`, and `CTX_EXTENSION_VERSION`, `ctx extension`'s private `CTX_PACKAGE_AS`, `CTX_PACKAGE_DATA`, `CTX_PACKAGE_OLD`, and `CTX_PACKAGE_DRIVER_CONFIG`, `CTX_PLATFORM`, the install's test seam, and the driver hooks' `CTX_DRIVER`, `CTX_DRIVER_DIRECTION`, `CTX_DRIVER_OLD_COPY`, and `CTX_DRIVER_BACKUP` are removed;
- the point's context exported by the call site:

| point | context |
|---|---|
| `scope-in-hand` | `CTX_UNIT`, `CTX_SCOPE` |
| `scope-concluded` | `CTX_UNIT`, `CTX_SCOPE` |
| `scope-dropped` | `CTX_UNIT`, `CTX_SCOPE` |
| `scope-reopened` | `CTX_UNIT`, `CTX_SCOPE` |
| `close` | `CTX_UNIT` |
| `load-pre` | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` |
| `load-post` | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` |
| `load-end` | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` (the last page) |

Order: module names in `LC_ALL=C` order first, then each module's hook lines in manifest line order.

What each hook kind's environment holds, beside the inherited rest:

| kind | identity | removed |
|---|---|---|
| point hook (`hooks/<file>`) | `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, its own `CTX_MODULE` and `CTX_MODULE_DIR`, `CTX_HOOK_POINT`, the point's context, `CTX_SCRATCH_ROOT` (the firing verb's, else its own) | `CTX_DIR`, every `CTX_EXTENSION_` and private `CTX_PACKAGE_` variable, every `CTX_DRIVER` variable |
| module part hook (`install`, `uninstall`) | `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT`, `CTX_EXTENSION_VERSION`, its own `CTX_MODULE` and `CTX_MODULE_DIR` | `CTX_DIR`, `CTX_HOOK_POINT`, `CTX_SCRATCH_ROOT`, the private `CTX_PACKAGE_` answers, every `CTX_DRIVER` variable |
| extension hook and readiness probe | `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT`, `CTX_EXTENSION_VERSION` | the same, and `CTX_MODULE`, `CTX_MODULE_DIR` |
| upgrade hook (migrate) | `CTX_HOOK_POINT=upgrade`, `CTX_ROOT`, `PWD`, `CTX_BIN`, `LC_ALL=C`, `CTX_MODULE`, `CTX_MODULE_DIR` | `CTX_SCRATCH_ROOT`, every `CTX_EXTENSION_` variable, every `CTX_STORAGE_` variable |
| driver hook (`prepare`, `finish`, `cleanup`) | the extension hook's, plus `CTX_DRIVER`, `CTX_DRIVER_DIRECTION`, and `CTX_DRIVER_OLD_COPY` and `CTX_DRIVER_BACKUP` where the run sets them | the extension hook's, and every `CTX_STORAGE_` variable |
| filter (`awk -f`) | `COMPACT_EXIT` on its command line | `CTX_MODULE`, `CTX_MODULE_DIR` |

Failure policy:

- Default: a non-zero hook warns on stderr, the remaining hooks still run, and the point's exit code is unaffected.
- `block` on a `# hook:` line: its first failure stops the point and fails it rc1. `scope-in-hand` carries no `block` word; the parser refuses it.
- The `upgrade` hook's hand-back: it prints one list of record writes per doc on stdout in the door's wire form; migrate lands them through the shared record door under the held freeze, with the freeze token as a value. A nonzero hook or refused landing leaves the step unstamped and `record.format: 1`.

Hooks reach the engine through the dispatch environment; when `CTX_BIN` is unset or not executable (a script run standalone), call sites skip hooks silently, so workers stay usable outside `ctx`.

## Wrappers over private implementations

The pattern for a set of similar verbs: one private implementation file, one thin wrapper per verb.

- The private file carries no `# command:` line in the manifest, so discovery ignores it: it is not a verb, and it never appears in help.
- Every wrapper carries its own declarations and execs the private file with its act name as the first argument; argv and rc pass through.
- The rhythm module keeps the same shape with one twist: the rhythm rule (the `rhythm` container's records, shadow order, and the builtin `authoring` body) is the pure core's over what the shared loop reads, and `ctx rhythm`'s five verbs and the stamp check on every `--rhythm` flag all answer through that one rule, so every caller shares it, the command line reads no rhythm file, and the unit module never parses one. The module ships no script.

```sh
#!/bin/sh
# summary: list a container's records, filtered by exact field values, or the declared containers
# usage: ctx store list <container> [--<field>=<value>]... [--json] | ctx store list containers [--dropped] [--json]
dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "$dir/store" list "$@"
```

One home for the logic and its validation; a clean verb table. The store module's verbs answer in the binary, and this workspace's own ideas module is one Rust binary beside its manifest (see Worked examples); the unit module answers in the binary too, its verbs over the record engine.

## Filters

Filters live under `.contexture/modules/<name>/filters/` or `.contexture/extensions/modules/<name>/filters/`. The run module's three filters are carried in the binary and answer first, in process; then every other module scans, the workspace modules before the extension modules (name order in each root), so a workspace or extension module can add an ecosystem filter without editing the base.

A filter is declared by a `# filter: <name> <program> [<arg>...]` line in the module manifest, and its selection rules live in `<module>/filter-rules/<name>`:

| key | meaning |
|---|---|
| `command: <regex>` | claims a wrapped command line (`ctx run <cmd>`) |
| `match: <regex>` | claims a stream by signature (pipe form), from the stream head |
| `stream: merged` | the command's stderr joins the filtered stream |
| `format-only: <reason>` | marker-less reductions are layout, not lost content |
| `default: true` | the filter no command or signature claims |

The rules file is not a program: a filter program may not be `filter-rules/<name>`. A declared filter is any program, in any language; it reads the ANSI stripped clean stream on stdin (the capture joined with stderr under `stream: merged`), its exit code is `COMPACT_EXIT` in the environment, and it writes the shortened output on stdout, its stderr discarded. A filter declaring `default: true` is the fallback after every claim and before the builtin log.

A module that declares no filter line offers no filter; a filter is declared by its `# filter:` line and its rules file, and nothing scans a folder.

The run module's own filters come first, then the workspace modules, then the extension modules, each root by name. When two filters claim one command line or signature, the first by that order serves and one stderr line warns, `[ctx: filter clash: <first> and <second> both claim: <what>; <first> serves, and run.filter-prefer settles it]`. `run.filter-prefer` in the workspace configuration is a space separated list of `<module>/<filter>` identities, the first listed claimant winning silently; write it through `ctx run config set filter-prefer '<list>'` (`ctx run config` serves `load`, `get`, `set`, `unset`, and `schema` over the core run schema, and the run module's own filters are `run/diff`, `run/list`, and `run/log`). The retired `priority` key is not a rules field: a filter-rules file carrying it is refused at that line and the filter claims nothing, so no filter takes over by itself. The builtin log filter remains the fallback. The directive is the POSIX extended regular expression the system awk reads from a string, over bytes. A declared filter runs its declared program with `COMPACT_EXIT` in the environment and no module tag or folder. The builtin three start no process. `ctx run --filter=<name>` resolves the builtin filters first, then the other modules in name order. A binary stream (a NUL byte in its first 8000 bytes) bypasses every filter, `--filter` included, so a filter never receives one.

A filter-only module declares its filter lines in a manifest with no command line: silent and unlisted. The builtin run module is that shape without a folder, its filters carried in the binary.

To test a filter without touching the live drawer, stage a sandbox workspace whose `.contexture/config` and `.contexture/modules/<name>/filters/` mirror the real layout: the lookup finds the sandbox's own drawer from the working folder, so the sandbox is self-contained; set `CTX_CEILING_DIRECTORIES` at the sandbox root when the run sits beneath another drawer. The upstream precedent is the vitest `filters` project (`tests/filters/`) and the extension's `toolchain-filters` project, which stage `base/` as shipped into a sandbox and pipe each pair through its `ctx run --filter`.

The filter guards (the binary gate, fail-safe passthrough of the exact bytes, notice-only, format-only recovery) belong to the engine: see `docs/the-engine.md`.

## Walkthrough

The steps below use the workspace modules root; an extension installs its feature module as the same folder under `.contexture/extensions/modules/`, the extension root. The engine discovers both.

### Add a verb

1. New module? `mkdir -p .contexture/modules/<name>` (or `.contexture/extensions/modules/<name>` for an extension module) and write the manifest with its `# summary:` line and its command, hook, or filter lines (add `# version:` and a `# description:` block when the module ships as an extension).
2. Declare the verb in the manifest, `# command: <verb> <program> [<arg>...]`, and write `help/<verb>` with the help keys at column 0 (`summary:`, `usage:`, `help:`, optionally `help-from: code` and `subcommand:` sections). A program holding a slash is relative to the module folder; a bare word comes from the PATH; `{module}` in an argument is the module folder. A script's leading comment block declares nothing; only the manifest does.

   The help file:

   ```text
   summary: what the verb does
   usage: ctx <name> <verb> <args>
   help: one detail line; repeat for more
   ```

   An awk verb starts `#!/usr/bin/awk -f` instead and writes its output on stdout. Keep that absolute shebang: Linux hands `env` the words `awk -f` as one argument, so `#!/usr/bin/env awk -f` fails there, while every supported system carries `/usr/bin/awk`.

   Write awk to the common subset of the supported awks, BWK awk (macOS), mawk (the Debian default), gawk, and busybox awk (Alpine's build and Debian's); the test suite runs on whatever awk the host carries, and no container matrix runs, so these rules and the censuses below keep the code in that subset. Four rules the shipped scripts follow:

   - Double a backslash by concatenation, never by a `gsub` replacement: the shipped encoders call a `bs_double` helper that splits on the backslash and rejoins with `"\\" "\\"`.
   - Write every escape by splitting and rejoining, never by a `sub` or `gsub` replacement carrying a backslash before another character; the governance project's awk replacement census (`tests/governance/awkrepl.awk`, run by `awk-census.test.ts`) keeps the form out of base, the workspace's ideas module, the extension module copies and hooks, the installer, and the tests.
   - Write a `split` separator as a regex (`/\//`, `/\t/`, `/\./`, `/\|/`), or as a bracketed string such as `"[\t]"` or `"[" SQ "]"` when it passes through a helper, never as a one-character string: two one-character strings stay, a single space (the default field splitting on every awk) and a newline, which splits alike everywhere. Escape a dot and a bar. The governance project's awk split census (`tests/governance/awksplit.awk`, run by `awk-census.test.ts` beside the replacement census over the same files, `extensions/*/tests` left out) flags a separator written as a one-character string literal other than those two.
   - Spell a tab inside a dynamic regex string as `"\t"` (the string then holds a real tab), never `"\\t"`: busybox awk reads the escaped form inside a bracket expression as a backslash and a `t`.

3. `chmod +x` the declared program.
4. Prove it: `ctx help` lists the module; `ctx <name> help <verb>` renders the help file; `ctx <name> help --usage <verb>` prints its usage lines; `ctx <name> <verb> -h` prints the same bytes rc 0 with an empty stderr (a verb declaring `help-from: code` shows its help mode output below the table); for each section, `ctx <name> <verb> <sub> -h` prints the bytes of `ctx <name> help <verb> <sub>` and an undeclared word refuses rc 1; `ctx <name> <verb> ...` runs it.

### Add a hook

1. Declare it in the module manifest: `# hook: <point> [block] <program> [<arg>...]`, repeatable, in the order the point runs them. Use one of the eight points or a lifecycle name; `scope-in-hand` takes no `block`.
2. `chmod +x` the declared program.
3. Probe at a real point: run `ctx unit scope turn-to <unit> <scope>` on a scratch unit and watch `scope-in-hand`, or `ctx unit close <unit> --outcome="..."` and watch `close`.

### Add a filter

1. Declare it in the module manifest, `# filter: <name> <program> [<arg>...]`, and write `filter-rules/<name>` with `command:` or `match:` and, when needed, `stream: merged`, `format-only:`, and `default: true`.
2. The program reads the stream on stdin and writes the reduced stream on stdout; its exit code is `COMPACT_EXIT` in the environment.
3. Probe the selection with `ctx run --filter=<name> <cmd>`, then the automatic path (`ctx run <cmd>` for command identity; a pipe for the signature). Watch stderr: a filter clash warning means another filter claims the same line; `ctx run config set filter-prefer` settles it.

### Add a whole module

1. `mkdir -p .contexture/modules/<name>/scripts` (or `.contexture/extensions/modules/<name>/scripts` for an extension module).
2. Write `module` with the summary, the version, the command, hook, filter and data-format lines, and the description block last; add `laws` when the module contributes law clauses, `data` when it stores records, and `declarations/<container>` for each container it declares.
3. Add a `help/<command>` file per command, a `filter-rules/<name>` file per filter, and the declared programs; declare `# hook: install` and `# hook: uninstall` when the module owns work beyond the overlay.
4. Packaged? Write the extension source root's `manifest` declaring the summary, the extension version, `kind: feature` (or `kind: driver` with a `# driver:` line and a driver part at `storage/drivers/<name>`; driver extensions are off until the storage move is reworked, and a driver extension's install refuses at either record format before any file lands), and one `# part:` line per part.
5. Prove it end to end: `ctx help` lists it; bare `ctx <name>` prints its help rc0; `ctx <name> help` lists the verbs; dispatch works; an unknown verb exits rc1 with the module help on stderr; `ctx _module .contexture/modules/<name>/module validate` and, when packaged, `ctx _package <extension>/manifest validate` are silent rc0; and, when it declares a data file, `ctx _data root`, `ctx _data record-write`, and `ctx _data record-get <key>` answer from a program ctx started.

### Migrate a module to the declarations

A module written before v0.88.0 declares in script headers and presence files; the release reads only the manifest, its help files, and its filter rules. Walk it once, and let CHANGELOG 0.88.0 name the breaks:

1. Verbs: move each `# summary:`, `# usage:`, `# help:`, `# help-from:`, and `# subcommand:` block into a `# command: <verb> <program> [<arg>...]` line and a `help/<command>` file with those keys at column 0. A script's leading block then declares nothing; an undeclared script is private.
2. Hooks: move each `hooks/<name>` file carrying `# ctx-hook` into a `# hook: <point> [block] <program> [<arg>...]` line; `install` and `uninstall` are lifecycle lines, never points, and the hooks folder is no longer scanned.
3. Filters: move each filter file and its `# command` or `# match` header into a `# filter: <name> <program>` line and a `filter-rules/<name>` file (`command:`, `match:`, `stream: merged`, `format-only:`, `default: true`). Drop `# ctx-filter-priority: over` and the `priority:` field; a clash warns and `run.filter-prefer` settles it. The program may be any language; declare its interpreter or program in the extension's needs.
4. Manifest fields: keep `# summary:` when a command line stands (a commandless manifest may omit it), keep `# version:` as the module's own version, and keep the `# description:` block last. `# requires:` stays reserved and refused.
5. Extension declarations: replace a free-text `# needs:` with `# os:` and ranged `# needs: <program> [<range>] [(<version flag>)]` lines, move a `hooks/probe` file to `# probe: <program>`, and add `# binary: <installed path> <platform> <file>` for a ready made program. A clashing module name now installs as `<extension>-<module>`; check the extension line records the chosen name.
6. Settings: keep the `config` schema, declare `# config: owner` in the manifest, and delete the script verb that sourced `config-lib` for `config_owner_verb`. `ctx <module> config load`, `get`, `set`, `unset`, and `schema` then answer over the installed name.
7. Prove it: `ctx _module <folder>/module validate` is silent rc0, `ctx help` lists the module, `ctx <module> help <verb>` renders the new help file, and the module's tests run.

### Move a module's records to declarations

A module written before record format 2 kept its container rules in `field:` lines in `data` and wrote raw bytes through `ctx _data put` and `batch`. Move it once:

1. Write `declarations/<container>` beside its manifest: `module`, `parent`, `name`, `description`, `minting`, one `fields` line per field (moving the `field:` lines from `data` there), the `moves` lines for any status field, the `remove` rule, and the mechanical fields. Remove the `field:` lines from `data`; keep its `key`, `root`, `suffix`, and search lines.
2. Rewrite its programs to write through `ctx _data record-write` with whole records, and to read through `record-get`, `get`, `list`, `scan`, and `search`. A conditional write names `if-version=absent` to create or `if-version=<N>` to change; a module that spans records retries from a fresh read on `ERR_CONFLICT`.
3. Prove it in a scratch workspace: the installer (or migration for a workspace module) writes the `_decl` records, a record write lands with its mechanical fields and one trace per change, a declaration break refuses `ERR_SCHEMA_VIOLATION`, and the module's tests run.

## Checklist

| check | command | expected |
|---|---|---|
| shell syntax | `sh -n <file>` on every sh verb and hook | silent rc0 |
| awk syntax smoke | `awk -f <filter> </dev/null` | parses and runs its BEGIN block |
| executable bits | `chmod +x <script> <hook> <install> <uninstall>` | the engine and the installer exec directly |
| manifest grammar | `ctx _module <module> validate` | silent rc0; a `# requires:` line, a duplicate field, an unknown field, a command without a summary, a bad command, hook, filter, data-format or config line, a description not last, or a text line (one opening with a blank included) refuses rc1 |
| manifest fields | `ctx _module <module> summary` / `version` / `description` / `commands` / `hooks` / `filters` / `data-format` | the values the engine and the compose read |
| extension manifest grammar | `ctx _package <extension>/manifest validate` | silent rc0; a missing summary, version, kind, or part, a bad kind, part, driver, category, tags, or container, a duplicate or empty field, a malformed description block not last, or a `# requires:` line refuses rc1 |
| extension manifest fields | `ctx _package <extension>/manifest summary` / `version` / `kind` / `parts` / `driver` / `category` / `pitch` / `when` / `os` / `needs` / `probe` / `binaries` / `tags` / `description` | the values the installer and catalog readers read (optional fields print empty when absent) |
| install hook | run it with `CTX_ROOT`, `CTX_EXTENSION_ROOT`, `CTX_MODULE`, and `CTX_MODULE_DIR` in a scratch workspace | rc0 and its effect observed; a second run leaves it unchanged |
| declarations | `ls <module>/declarations`; install in a scratch workspace; `ctx _data record-get _decl/<container>` from a program ctx started | each declaration file lands as a `_decl` record; a write breaking it refuses `ERR_SCHEMA_VIOLATION` |
| the doorway | `ctx _data root`, `record-write`, `record-get <key>`, `get`, `list` from a program ctx started | rc0 and the answer shapes the doorway section states; the same call with `CTX_MODULE` unset refuses rc1 naming the tag |
| module listed | `ctx help` | the module name with its summary |
| module help | `ctx <module>` and `ctx <module> help` | rc0; the verb table |
| verb detail | `ctx <module> help <verb>` | the usage and help lines |
| usage lines | `ctx <module> help --usage [<verb>...]` | only the declared usage lines, two-space indented under `usage:` |
| verb help flag | `ctx <module> <verb> -h` and `--help` | rc0, empty stderr, the bytes `ctx <module> help <verb>` prints |
| subcommand help | `ctx <module> <verb> <sub> -h` and `--help` | rc0, empty stderr, the bytes `ctx <module> help <verb> <sub>` prints |
| unknown subcommand | `ctx <module> <verb> <unknown>; echo $?` | `1`, one line and the verb help on stderr |
| dispatch | `ctx <module> <verb> ...` | argv, streams, rc pass through |
| unknown verb | `ctx <module> <unknown>; echo $?` | `1`, module help on stderr |
| bare module | `ctx <module>; echo $?` | `0` |
| hook probe | run a real point, e.g. `ctx unit scope turn-to <unit> <scope>` on a scratch unit | the hook's side effect observed |
| filter selection | `ctx run --filter=<name> <cmd>` | the filter selected, no filter clash warning |
| durable data | read every redirect and file command of the module (the governance durable write census holds the shipped ones) | each lands under `$CTX_SCRATCH_ROOT` (or `.contexture/tmp/`) or goes through the doorway's record operations; anything else does not move with a driver switch (driver extensions are off until the storage move is reworked; their install refuses at either record format) |

## Worked examples

### the worked example extension: notes, from manifest to test

[`tests/fixtures/worked-package/`](../tests/fixtures/worked-package/README.md) is this guide's worked example: a feature extension that carries one module and nothing else. It is authoring material, never a catalog entry, and its test is the proof the checklist describes. Read it beside this page:

- `manifest`: the extension manifest, with the summary, the extension version, `# kind: feature`, the `# needs: sh` line, and one `# part: module modules/notes` line.
- `.contexture/extensions/modules/notes/module`: the module manifest, with the summary, the version, the `# command: keys`, `# command: put`, and `# command: show` lines, the `# hook: install sh {module}/install` lifecycle line, and the `# description:` block last.
- `.contexture/extensions/modules/notes/help/`: one help file per command, `keys`, `put`, and `show`, carrying the summary, usage, and help lines the engine renders.
- `.contexture/extensions/modules/notes/laws`: one `@append @laws` clause, the fragment the compose merges.
- `.contexture/extensions/modules/notes/data`: only `key: <owner>/<slug>`; the namespace is the module's folder name, `notes` (a `namespace:` line refuses), the root defaults to the namespace, and the suffix is empty.
- `.contexture/extensions/modules/notes/declarations/note`: the container's declaration record, written as a `_decl` record on install.
- `.contexture/extensions/modules/notes/install`: the install program the lifecycle line names. The extension installer runs it after the overlay and the record; it seeds one welcome note through the module's own verb, reached by the hook's folder name so an aliased install seeds it too, and leaves a present note unchanged.
- `.contexture/extensions/modules/notes/scripts/`: the private `notes` implementation (undeclared, so it is not a verb) and the `put`, `show`, and `keys` programs the manifest declares. The implementation writes whole records through `ctx _data record-write` and reads through `record-get` and `list` with no namespace, so no script names the configured driver, a storage path, or a storage library; the doorway serves the module's own namespace from `CTX_MODULE` and `CTX_MODULE_DIR`.
- `README.md`, `tests/`: the extension prose and the test; neither installs, and the extension source root carries no install script, since `ctx extension install` takes its root.

The test (`tests/notes.test.ts`, a vitest file) stages the shipped base in a sandbox, copies the extension into the sandbox's catalog, installs it there through `ctx extension install` with its extension source root path, and proves the manifests, the landed laws and data files, the install hook's seed, the notes roundtrip through the verbs, the malformed key refusal, the re-install's no-overwrite rule, and the uninstall asking for the notes, keeping them on `--keep-data`, and the re-install bringing the module back over them. It belongs to the `packages` vitest project, which also proves the extension installer itself; run it from `tests/`:

```sh
bun run test:packages
```

The extension shows the whole path the sections above describe: a module part under the extension root, a module that calls the doorway and never the driver, a declared container shipped as a declaration file, a declared install lifecycle program that uses its own verbs, and a test that stages the shipped core rather than the live drawer.

### the store module: generic data with no module of its own

The builtin `store` module (`.contexture/modules/store/`) keeps generic data with no module at all: where the notes extension needs a manifest, a data file, a laws fragment, an install hook, a private implementation, and three wrappers, a store container is one declaration, `ctx store put containers/notes --description="..." --minting=given --add-fields="body: required block"`, and its records are written, listed, checked, and searched through the store's own verbs, each write checked against the declaration. A module of your own still earns its keep where the data carries rules the store does not hold: a rule tying fields together, a never-remove rule, verbs beyond get, list, put, set, delete, check, and search. The store follows the same folder shape as any module: a module manifest, a laws fragment, a data file declaring `root: .contexture/store` and `key: <container>/<id>`, and no script, since its eight verbs answer in the binary: the declaration grammar, the typed record validator over the declaration (the storage crate's `fields`), and the record grammar all run in process, and the verbs never name a driver. A container's declaration is a declaration record in the store namespace's `_decl` area, and the old address `containers/<name>` maps to it as a kept alias. The store's `config` verb is the storage configuration's one owner verb, its keys under `storage`. See [the engine guide](the-engine.md) for its verbs.

An extension may declare a container it owns in its manifest (`# container: <name> <declaration file>`): the install declares it with the extension as owner, the owner is a kept line `ctx store get` prints and no user write names (a user `ctx store set` or `delete` of an owned declaration refuses naming the extension), a name a live declaration holds refuses the install asking for `--as=container:<name>=<alias>`, and the uninstall's keep or delete answer covers it (keep leaves it live and owned; delete clears its records and leaves the declaration dropped with every id retired). The update preview prints a changed declaration's content and field diff, `ctx store check <name> --declaration=<file>` names the records a change would break, and an update that drops the line takes the same answer. See [the extensions guide](extensions.md#containers-an-extension-owns).

### ideas: a container promoted into a module of its own

This workspace's own idea dump, `.contexture/modules/ideas/`, is the store's counterpart: a container whose data carries rules the store does not hold, so it lives in a module. It is never shipped; its folder sits in the live drawer and stays tracked through `.gitignore` whitelist lines, so its code is never lost while its data stays untracked in the drawer.

- `data`: `root: .contexture/ideas` and `key: <id>`; the container's fields live in its declaration record `_decl/idea`, which lands with a fresh workspace's init and with migration. The record holds `what` and `why` blocks, `status` (`OPEN`, `PICKED`, `DROPPED`, default `OPEN`), `dumped` (never changes), `picked_by`, `reason`, and `note`, with the idea declaration's moves (`add`, `pick`, `drop`).
- `module`: one Rust binary beside its manifest; every write goes through `ctx _data record-write` as a whole record with `if-version` conditions, retrying on conflict, and reads go through `ctx _data record-get`, `list`, and batched `get`. The module embeds the idea field schema and the declaration's status-move pre-checks and hides the mechanical fields from every printed view.
- `laws`: the module's law fragment under `@append @ideas`, composed into the generated layer: the dump is managed through the `ctx ideas` verbs, an idea lands as a light entry and is loaded on demand only through `ctx ideas get <id>`, never at boot, picking one up means beginning the unit (`ctx unit begin`) and picking the idea with that unit, and an idea is never deleted. The idea dump's law lives here alone; the workspace overlay carries no ideas line.

The ideas module is the worked case for a module written after record format 2: a declarations-only container, whole-record writes through the private door, conditions on versions, traces and mechanical fields kept by the shared logic, and printed views that show the record without them.
