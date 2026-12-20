# Modules: the module contract

`ctx` is the engine: discovery, help assembly, dispatch, the run engine, and the hook runner. Modules declare; the engine assembles. A module teaches `ctx` a namespace of verbs, implicit hook points, or stream-compaction filters, and nothing in the engine changes when one is added.

This page is the authoring contract: what to write, where it goes, and how to prove it works. Before you write, run `ctx extension guide [<topic>]` and follow the builtin `authoring` rhythm (`ctx rhythm show authoring`): the guide gives the stance and the no-code patterns, and this page gives the contract's depth. The engine's own behavior (run guards, load paging, audit classes, the named looks) lives in `docs/the-engine.md`; the sections below point there instead of restating it.

## Anatomy

The standard module folder is a directory under `.contexture/modules/` (the workspace modules root) or `.contexture/extensions/modules/` (the extension root, where an extension installs a feature module):

```text
.contexture/modules/<name>/
  module        the manifest: # summary, # version, # command, # hook, # filter and # data-format lines, and a # description block
  laws          the typed-block law fragment the compose reads           (optional)
  data          the module's store declaration (see The data file)      (optional)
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
- The `laws`, `data`, `config`, `install`, and `uninstall` files are read by the compose, the storage core, the configuration owner (part of the native engine, the ctx binary), and the extension installer, never by the engine dispatch itself; a module that uses none of them is complete with the manifest and its declarations.
- Declarations are `# key: value` lines in the module manifest, and a command's help is a `help/<command>` file; a filter's selection rules are a `filter-rules/<name>` file. A script's leading comment block declares nothing: the manifest is the only declaration, and a file the manifest does not name is private.
- A declared program is a path relative to the module folder or a bare word on the PATH, and it must be executable (or be the interpreter it names). The engine execs a declared program directly; a file without the executable bit refuses, so the bit is part of the declaration.
- An extension ships this folder as its module part; the extension overlay installs it whole, and the folder is the single source for the engine, the compose, the storage, and the installer.

The builtin `unit`, `lane`, `rhythm`, and `store` modules ship with the base under `.contexture/modules/`; the `run` builtin's filter pack is a filter-only directory there, silent and unlisted; the storage core at `.contexture/storage/` (including its core `config` schema) is not a module but rides the same payload (the configuration owner, the extension installer and uninstaller, and the driver extension run are part of the engine, the ctx binary); the law sources at `.contexture/laws/` (the core law source and the composer) ride it too; a module you add is workspace-owned. See Payload.

### The interface rule

The ctx interface is the only user/agent-facing surface: a module's commands, its manifest summary, and the help it declares. Anything not served through that interface stays module-private inside the module folder, a file the manifest does not declare (the docs module's corpus grammar is the worked case: `scripts/doc.grammar`). Agents address the interface, never a file path. There is no standard shared folder for such assets: a module that needs one carries it in its own folder, so the extension root has no `templates/` part, no extension declares one, and an internal asset is never shipped into a shared drawer location.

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
| `# data-format:` | a positive whole number without a leading zero | workspace-migrate's upgrade step |
| `# config:` | the word `owner`; the module ships a `config` schema file beside its manifest | the engine: it answers `ctx <module> config` and lists the verb in the module's help |
| `# description:` | a hash block: the `# description:` line and every `# <text>` line after it, to the end of the file; a bare `#` is a blank line | the compose: the module preamble in the generated law layer |
| `# requires:` | reserved and refused | the reader refuses it; a silently ignored requires is a defect |

- The declaration lines stand before the description block; the description stands last because its block runs to the end of the file. The summary is optional only when the manifest declares no command, and a manifest that declares lines of another kind but no command is never listed.
- A command name follows the verb slug rule (letters, digits, underscore, and dash, starting with a letter or digit); `help` is engine-owned and refused. A filter name holds letters, digits, dot, underscore, and dash, starting with a letter or digit.
- A program holding a slash is a path relative to the module folder, with no leading slash and no empty, dot, or parent segment. A bare word is found on the PATH and must be a declared need of its extension, enforced at install before any write: a word the PATH lacks refuses naming the word, and a word the extension's needs do not declare refuses naming the line to add. `{module}` in an argument is the module folder's absolute path; it belongs in an argument, never in the program.
- A hook point is one of `stamp`, `task-landing`, `close`, `load-pre`, `load-post`, `load-end`, and `refresh`; `install`, `uninstall`, and `upgrade` are lifecycle names and take no `block`. A point's hook lines run in manifest line order within the module.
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

The keys are the help file's own grammar (`summary`, `usage`, `help`, `subcommand`, `help-from`); the engine reads `ctx <module> help <command>` and `ctx <module> <command> -h` from the help file. A `help-from: code` runs the command's declared program once in help mode, with `CTX_HELP=1` and the `CTX_HELP_*` names, bounded at 5 s, and appends its output below the table. A command with no help file renders an empty summary and table; `ctx extension check` names it later.

### The laws file

A module that contributes law clauses ships a `laws` file beside its manifest: a typed-block fragment in the overlay grammar (`@append @laws`, `@append @subagents`, `@append @git`, and so on). The compose reads every installed module's laws file and merges its clauses under the block keyword; a module with no laws file is valid. The docs module's file carries the eleven docs laws and its layout, boot, and close clauses; the lane module's file carries the lane-isolation subagent clauses; the git module's file, the git extension, carries the `@git` section and the boot ground check. A module contributes to a core generic section or its own artifact, never into a workspace-owned rhythm or another module's framing; its functional instructions never contradict another module's or the core's.

### The law layer and the compose

The agent's laws are one generated layer, assembled from the core law source, the installed modules, and the standalone law parts. The four delivery files are the base loader (`AGENTS.md`), the generated layer (`AGENTS.generated.md`), the workspace overlay (`AGENTS.workspace.md`), and the local overlay (`AGENTS.local.md`).

The core law source is `.contexture/laws/core.md`. It carries the 14-block skeleton in order, `@laws` through `@update`: the general laws, the layout, the boot sequence, the interaction rules, the rhythm contract, the dispatch contract, the refresher, the close and handoff steps, and the update rule. The four record sections (`@record`, `@journal`, `@backlog`, `@query`) are the unit module's own framing; the unit module's laws file also supplies the record clauses under the generic `@refresh`, `@close`, and `@handoff`, and the `sweep-consent` law under `@laws`: the agent runs no sweep that writes (`ctx unit migrate --sweep` or `ctx store check --leftovers --sweep`, with or without `--delete`) without the human's word in the session, the dry run (`--dry-run`), which writes nothing, being the one form it runs without that word; on the leftovers nudge of `ctx unit list` it tells the human what was found, runs and shows the dry run (`ctx unit migrate --sweep --dry-run --all`), and asks whether to move the leftovers into a backup or delete them; the nudge, a plan, or a word from an earlier session is never that word. The loader names only the generic core sections (`@laws`, `@layout`, `@module`, `@boot`, `@interact`, `@rhythms`, `@subagents`, `@refresh`, `@close`, `@handoff`, `@update`); every module adds its own sections, clauses, and duties, so the layer carries more than that list. The git extension's `@append @git` is the custom section after `@update` when the extension is installed.

The merge is keyed by block keyword. A module's clause under an existing keyword appends to that block; a new keyword creates a custom section after the last core block (`@update`), in first-occurrence order. A module's laws fragment may only `@append`; a `@replace` there refuses. Each effective module with a summary contributes one `@module` preamble after the `@layout` block: its summary, its description, and the `ctx <module> help` pointer. A module whose installed name differs from its original name (an automatic clash name or an `--as` alias) is framed: the composer writes one indented line under its `@module` header, `(module <installed>, originally <original>)`, and ends every law clause the module contributes in every block with the same parenthetical, so a clause naming the module literally stays connected to its installed name. For a listed module the summary is the same line the engine lists; a commandless module with a summary stays unlisted and still gets its preamble and pointer. A module with no summary contributes no preamble, while its laws still merge and its bytes feed the sources hash.

The effective module set is every module folder holding a manifest: the workspace modules first, then the extension modules, each root in byte order; a colliding extension module is skipped. Discovery is narrower: it lists only a module whose manifest declares a command, so a commandless module composes without appearing in `ctx help`. The compose reads a module's laws file beside its manifest and its manifest fields in the grammar `ctx _module` reads. The standalone law parts are the extension root's `laws/` files and the law fragments the extension installer records in `.contexture/extensions/.state/<extension>.files`; a standalone part carries clauses, never a preamble. The overlays are not inputs to the composition.

`ctx compose [--check]` runs the composer, part of the engine (the native ctx binary): the engine answers the verb itself, before discovery, composing in process, and the extension installer runs the same composition after it changes the installed set, so no other surface names it. The composer starts no program: it reads the manifests, the reserved names, and the law sources itself. The composer writes `AGENTS.generated.md` at the workspace root, a gitignored file built at install and boot; the base ships the core source, never a tracked generated layer. The header is one deterministic line carrying the core version, the core cksum, and a sources hash over the core source, the extension versions, the module versions and descriptions, and the law fragment bytes; no timestamp; both checksums are POSIX `cksum` values. Two compositions of the same inputs are byte-identical. Every source reads alike in LF and CRLF (the core source, the fragments, the manifests, the install records, and the overlays: a carriage return before a newline is read away, and the checksums are taken over that LF reading, so a CRLF checkout composes the bytes its LF twin does); the layer is written LF.

`ctx compose` verifies and recomposes. With `--check` it writes nothing, not even scratch, and exits 1 on a stale generated layer; by default it recomposes only when the bytes differ. A symbolic link at the layer's place reads as stale: the default run replaces it with the composed file, so the legacy cleanup never leaves the root layer dangling. A default run, whether it wrote or found the layer current, also removes the layer an older composer left at `.contexture/laws/AGENTS.generated.md`, printing one stderr notice (`compose: removed legacy .contexture/laws/AGENTS.generated.md`), and exits 2 when that removal fails, the root layer already written; `--check` never removes it. The cleanup is temporary: a later release retires it (the idea legacy-sunset). It refuses rather than composes a doubtful layer: an edited core (a block missing, extra, or reordered), a fragment carrying `@replace`, a module manifest carrying `# requires:`, a missing or unreadable law fragment, an unreadable overlay or install record, a duplicate law slug across the generated layer and either overlay, and a missing core source. The law slugs are unique across the generated layer and both overlays; the overlays stay separate files, checked, never merged. A duplicate is the boot refusal a workspace meets after an upgrade that moves laws from an overlay into a module.

The explicit `ctx compose` also repairs the drawer's runtime after a successful default composition when its anchor or any of the seven placed entries is not ready: unix accepts an absolute link to a searchable file or a plain regular searchable anchor with seven searchable entries, and Windows accepts a regular nonempty anchor and seven regular nonempty entries, writing the anchor and entries from the running binary. A complete seven plain-copy layout with no anchor normalizes, a ready or complete plain runtime is left alone, `--check`, help, usage refusals, and failed compositions write no runtime, success stays silent, and a repair failure prints one rc 2 line naming the runtime anchor and remedy. The embedded composition the installers, uninstallers, settle recovery, and migrate call, and `ctx init`'s composer call, stay pure composition.

The loader is the base `AGENTS.md`: its first instruction runs `ctx compose` (compose or verify) and stops on its error line, then loads the generated layer whole, its second instruction naming the generic core sections and stating that every module adds its own sections, clauses, and duties, each duty followed as steps in the framed order with its gates, and that the laws bind, then chains the workspace overlay and the local one. The generated layer is the lean what of the installed modules; the `ctx <module> help` pointers, the law workflows, and the rhythms carry the how. The generated layer sits at the root beside the loader: a standalone repository ignores it with the root-anchored line `/AGENTS.generated.md`, and a deny-by-default workspace keeps it ignored by its `*` line, whitelisting the AGENTS files by name, never with an `AGENTS*.md` glob.

The merger's tests are the vitest `laws` project (`tests/laws/`, `bun run test:laws` from `tests/`): the synthetic fixture, the base-only golden (the base's unit, lane, rhythm, and store modules, no docs), and the planted failures (an edited core, a duplicate slug, a `@replace` fragment, a `requires` line, a missing or unreadable fragment, an unreadable overlay or install record, a stale generated layer, a changed extension version, and a nondeterministic input). It also proves the loader's first instruction, the absent and stale boot behavior with the legacy layer cleanup, the docs laws and clauses, the lane clauses, the base-only composition, and the installer recompose; the manifest reader's own shapes are the `engine` project's.

### The data file

A module that stores data through the generic storage layer ships a `data` file beside its `module` file: one `field: value` line per field and a line starting with `#` a comment. `key` is required; the namespace is never declared, since it is the module's folder name (its installed module name), so a `namespace:` line refuses as an unknown field naming the fix; `root` (default: the namespace), `fallback_root` (a deprecated root a file store reads after the root and never writes, neither the root nor nested with it; none by default), `suffix` (default: empty; at most 48 bytes, and empty only beside a fixed depth key pattern, one with no `<name...>` placeholder, so one key is never another key's folder: the storage core refuses either declaration rc 1 naming its line), `search` (`flat` or `documents`), `format`, `fields`, `title`, `snippet`, the repeatable `document` rule, the repeatable `unsearched` line, and the repeatable `field` line (below) are optional; a data file names no search modes (the configured driver registers them) and no change log (it left the storage contract at contract 4, and contract 5 does not carry it), so a `modes` line or a `changes` line refuses as an unknown field naming the fix. A key pattern carries one `<name>` placeholder per slash-separated segment, and its final segment may be a multi-segment `<name...>` placeholder, so a module's main and deeper keys share one pattern (the unit module's `<unit>/<path...>`; the docs module's fixed `<repo>/<slug>`). Every key the module writes meets the storage core's one key and value rule. The resolver's dispatch checks before any driver runs that each segment opens with a letter or a digit and holds only letters, digits, dot, underscore, and dash, at most 200 bytes a segment and 512 a key, that each key matches the namespace's declared key pattern, that no segment but the last ends with the suffix under a `<name...>` pattern, and that a value is at most 16 MiB; the driver checks under its namespace lock that no leading run of segments folds under ASCII case onto a stored one of another spelling, and that no new leading run ends in a segment Windows cannot store as a file name (one ending in a dot, or whose part before its first dot is `con`, `prn`, `aux`, `nul`, `com0` to `com9`, or `lpt0` to `lpt9` in any letter case, refused on every operating system, while a run already stored stays writable, readable, deletable, and movable). A key outside the rule refuses with the store function's own line, which the module's verb re-frames under its label, so a module minting keys from user input (a unit, lane, record id, or doc slug named `con`, `aux.md`, or `v1.`) meets the refusal at its first write. An unknown field refuses. A declared `root` and `fallback_root` apply only under the module's own name: installed under an alias, a module stores under its namespace, the alias, with no fallback root, so it never shares the storage root of the module it copies. The storage core reads and validates the declaration through the pure core at every store call at the resolver's front door before any driver runs, the data file of the module folder named after the namespace (the workspace module first, as discovery resolves the name), then the declaration an extension uninstall kept under that name (the kept data, below); the driver reads only the root, fallback root, suffix, and namespace facts its nature needs and judges neither the declaration's grammar nor a key's pattern, because the pattern check, declaration validation, exact search, and health verdict all live above the driver in the pure core and the front door. The twin and reserved-name rule is a rule about keys that needs the keys a driver lists: its home is grounded in the pure core (`ctx_core::store_rule`) for the front door to apply over the live keys a driver lists, while today the posix and fixture drivers carry the fold set and reserved test in their own twin pass. A module with no `data` file uses no store.

Durable data lives only in the store. Whatever a module must still hold after its verb ends is a key of its own namespace, written through `ctx _data`, the private doorway a module's own programs use (The doorway to a module's own data); the configured driver alone holds it, and installing or uninstalling a driver extension moves exactly the store's namespaces, so a file a module keeps anywhere else (the workspace, the drawer, a folder a caller names) stays behind on a driver switch, and under any driver but posix nothing reads it back. Outside the store a module writes only scratch: the per-verb root dispatch exports as `CTX_SCRATCH_ROOT`, else the drawer's `.contexture/tmp/`, else the system temp when the drawer cannot hold it; no driver switch carries scratch. Derived data the module rebuilds from code and the store may live outside it (the ast-doc-graph JSON graph store and its cache folder). Upstream, the governance durable write census (`tests/governance/durable-writes.test.ts`) holds the shipped core, the extensions, `install.sh`, and the worked extension to this: a new write outside scratch fails it, naming the file and line, until the census table names the scratch variable it proves or lists the line under its class with a reason.

A module's own programs call `ctx _data` with no namespace: the engine names the caller in `CTX_MODULE` and `CTX_MODULE_DIR`, and the doorway serves that module's own namespace alone. A program ctx did not start, or one whose folder names another module, refuses with one line naming the need; the engine runs every verb, hook, and part hook with those tags. Another module's data is read through that module's `ctx` verbs (`get`, `search`), never through the doorway, so a module installed under another name (an alias) needs no change to its code. A program that needs its own namespace's name reads it through `ctx _data root`, whose answer carries the namespace and its declared root. The grammar, the key rule, the six store functions, and the search schema are in [The engine](the-engine.md) (The storage layer); the docs module's file is the worked declaration.

A module whose writes must hold an invariant across keys reads them, writes one conditioned `ctx _data batch` (an `if-match` line per action), and re-reads and re-applies on `ERR_CONFLICT` with a bounded retry; the doorway holds no lock across calls, so nothing is left held by a crash and nothing differs per host. A create writes with `--if-match=absent`; a change writes with the fingerprint the read answered. The typed record verbs (`record-get`, `record-put`, `record-set`, `record-check`) apply the store's write forms and the data file's `field` lines, and `ctx _data fields` answers the declared lines.

A module whose container takes fields declares one `field` line per field in its data file (the grammar below) and gets checked writes through the doorway's record verbs: `record-put` creates (an existing key refused `ERR_ENTITY_EXISTS`, the defaults filled at create), `record-set` changes (a missing key refused `ERR_ENTITY_NOT_FOUND`), and `record-check` reports what a write would break without writing. The reader fills an absent static default at read and never stores it; a broken write refuses one line (`ERR_INVALID_ARGUMENT` for malformed input, `ERR_SCHEMA_VIOLATION` for a broken declaration). Every value is a string, and a rule tying fields together stays in the module.

A module can declare its container's fields in its data file instead, one `field` line per field in the same grammar a store declaration uses:

```text
key: <id>
field: what: required block
field: status: optional line one-of OPEN|PICKED|DROPPED default OPEN
field: dumped: optional line default today
```

The blanks after `field:` are the file's separator, while the declaration keeps its own (one blank between clauses, none trailing). The data reader checks every field line through the field validator's declaration rules at every read of the data file, so a malformed line, a reserved name, or a name declared twice refuses every doorway call of the module with one line naming the data file line (`line 3: field 'status': the presence clause is required or optional, not 'mandatory'`). The module then writes through the doorway's record verbs rather than staging the declaration itself: `ctx _data record-put <key> [write forms]` creates a record (an existing key refused `ERR_ENTITY_EXISTS`, the defaults filled at write), `record-set <key> [--if-match=<fingerprint>] [write forms]` changes one (a missing key refused `ERR_ENTITY_NOT_FOUND`), and `record-check <key> [write forms]` reports what the write would break without writing, each applying the declared field lines and the reserved ref list. A `ref` stays the module's own, as the store keeps it, since `ref` is a reserved name; a module with no `field` line (the unit and docs modules) never meets any of it. This workspace's own ideas module declares its container this way (see Worked examples).

### The doorway to a module's own data

A module's own programs reach its drawer through `ctx _data`, the private doorway the engine answers before discovery and names in no help, law, or list, the way `ctx _module` reads a manifest for its author. The caller is the module ctx started the program for: `CTX_MODULE` names it and `CTX_MODULE_DIR` its folder, both exported at dispatch and by every point hook and module part hook, so a program ctx did not start carries neither and is refused, a folder that names another module is refused, and a module that declares no data file is refused naming the file it needs. The namespace is the caller's own, and every call lands at the storage core's resolver with it, so every gate, the uninstall keep or delete answer, and the storage move cover the drawer unchanged. Nothing of the drawer reaches `ctx help`, the laws, the search, or `ctx store`: the doorway is the extension's own, addressed by the extension alone.

- `ctx _data get <key>...` answers the raw value as the store's get does; `--raw` answers one key's value with its fingerprint on a header line (`fingerprint: <hex>`), so a shell caller needs no decoder; `--fingerprint` answers one line per key, `{"key":"...","fingerprint":"...","value":"..."}`, the value a JSON string or `value_b64` when the bytes are not UTF-8, and an absent key's fingerprint the word `absent`.
- `ctx _data put <key>` writes the value it reads on stdin; `list [<prefix>]`, `delete <key>`, `scan`, and `search <text>` answer the storage layer's own one line JSON and exit codes; `batch` reads the storage batch payload on stdin.
- `root` answers the folder the data file declares, relative to the workspace, while the built in posix layout serves it, and empty under an external driver, whose layout is not the drawer's; `fields` answers the declared field lines.
- `record-get <key>`, `record-put <key>` (create only), `record-set <key>` (update only), and `record-check <key>` (validate without writing) read and write the typed record the `field` lines declare, keyed by the data file's pattern, and take the store's write forms (`--<field>=`, `--add-<field>=`, `--remove-<field>=`, `--unset=<field>`, `--stdin=<field>`) with `--add-ref=`, `--remove-ref=`, and `--unset=ref` for the reserved ref list, each added ref checked for the `<owner>#<path>` shape.
- Every write is safe on its own: the namespace lock covers each call, a batch lands whole, and `--if-match=<fingerprint>` (or `--if-match=absent`, a create only write) makes a write conditional: the condition and the write are one call under the namespace lock on every driver that declares `store.cond`, refused `ERR_CONFLICT` rc 1 with `<function>: error: <key> changed since the read` when another run changed the value and `ERR_ENTITY_EXISTS` when an absent condition meets a stored key, while a driver that declares no condition refuses the conditional write rather than overwriting a change it did not read. The fingerprint is the lowercase SHA-256 hex of the value bytes, computed by the caller for the condition and checked by the driver against the stored value; a batch carries an `if-match=` line per action and refuses whole when any condition changed, while a condition line naming no fingerprint, a second line for one action, or a line outside an action refuses `ERR_INVALID_ARGUMENT` before anything lands. A caller that holds an invariant across several keys reads them, writes one batch conditioned on every one it read, and retries from a fresh read on a conflict: the doorway holds no lock across calls, so nothing is left held by a crash and nothing differs per host.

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
# requires: ...                    reserved; refused
```

- The extension version is the install version: the installer, a re-install (upgrade), and the generated law hash read it. The module file's `# version:` is the module's own version and is not the extension version; a single-module extension whose module file carries a version line holds the same value in both places (a module file without one is exempt), but the extension manifest is authoritative. A release that changes the extension's payload (its `.contexture` tree, plus any extension-root file a part hook applies at install) bumps the extension version by the version rule, and a single-module extension moves its module file's version with it; the governance `plugin-versions` check reads red until both move, its lockstep case comparing the module file with the manifest (`docs/extensions.md`, Kinds and parts).
- The two kinds: `feature` (no driver; any non-driver parts, including a module-less extension) and `driver` (a storage-driver extension: exactly one `driver` part, a `# driver:` name, and a `# format:` storage format version). A feature extension may be a module extension or carry only rhythms, filters, hooks, or a law fragment. A driver extension carries no module part (the reader refuses one, since its install and uninstall move the record) and ships no module file.
- A `# part:` line names a part type and the path it installs, relative to the extension's `.contexture/extensions/` tree (the extension's source mirrors that tree). The types are `module`, `driver`, `laws`, `rhythms`, `hooks`, and `filters`. A module part is one folder under `modules/`; a driver part is `storage/drivers/<driver>`; a rhythms part is under `rhythms/`; a laws part is a law-fragment file or a folder of fragments. The installer overlays only the declared parts and refuses a payload file outside them, so the manifest is the install's coverage declaration, not a comment. A `templates` part is not a type: an internal asset rides in its module (see The interface rule).
- The module file stays the manifest for a module extension: the extension manifest declares the extension, the module's manifest declares the module. A module-less extension has the extension manifest and no module file.
- Host needs are manifest lines, checked by the installer before any write and answered by `ctx extension search`, `ctx extension catalog`, and `ctx extension info`. `# os:` lists the platform tokens the extension supports (`macos`, `linux`, `windows`; a line listing any other token refuses); absent means every host, and a host outside the list refuses naming the host and the list. `# needs: <program> [<range>] [(<version flag>)]` repeats, one program on the PATH each, with an optional approved range (`>=1.22`, `>1.22`, `<=1.22`, `<1.22`, or `=1.22` over dotted numeric segments; a missing segment reads 0) and the version flag that asks the program for it (`--version`, `version`, and so on; the flag stands last and a ranged need declares it, except `ctx`), as in `# needs: go >=1.22 (version)`. A version is read only when a range is declared, only from an rc 0 answer, under a five second bound with stdin from the null device, its first dotted numeric run compared (so `go version go1.22.3` reads 1.22.3); an absent program, a failed answer, or a missing version refuses the install naming the need and what the machine has. `needs: ctx <range>` compares the running binary's own version, never a PATH lookup. The search, catalog, and info answers resolve every need without running a declared probe: an extension's probe reads not run unless `--probe` opts in on the human's go, `--no-probe` is the explicit skip, and install still runs the feature probe. After these checks and before any write, the installer reads every module part's command, hook, and filter lines: a bare program word must be among the declared needs, so a word the extension forgot refuses naming the word and the needs line to add, and a declared word the machine lacks refuses here as an unmet need.
- The installer's own source tools are separate from an extension's needs: a git URL, a GitHub source, or a configured catalog repository runs the machine's `git`; an archive downloads with `curl`, else `wget`, and extracts with `tar` (a `.zip` with `unzip`, else `tar`). A missing tool refuses the install rc 2 naming it before any workspace write, so these are ctx's needs and an extension never declares them. The fetched source lands in the per machine extension cache (the OS cache folder, overridden by `CTX_CACHE`, never a `.contexture` folder; the core law's `workspace-confinement` names it as ctx's one write outside the workspace), keyed by the source and the exact commit or sha256, so a bare install reproduces a pin from it. The cache is also where an update reads the installed copy's declarations for its changed set, and it has no eviction or size bound today.
- `# probe: <program>` declares the extension's readiness probe, one program in any language (a path relative to the extension source root, or a PATH word), run at install, and in search, catalog, and info only on an explicit `--probe`, with stdin from the null device and no tag. It answers `0` ready, `1` unmet, `3` partial, and any other code an error: a feature extension's install refuses on 1 and installs on 3 with a warning naming the partial line; a driver extension's run refuses on 1 and 3 alike (its install moves the record). An extension declaring no probe reads ready. The old `hooks/probe` file is not a discovery path: only the declared line runs.
- `# binary: <installed path> <platform> <file>` declares a ready made program, one line per released platform. It is the ideal way to ship a compiled extension, so its users install nothing, and it is never required: an extension shipping source under a declared `# needs:` line stays valid. The installed path is relative to `.contexture/extensions/`, inside a declared module part (`modules/<module>/bin/tool`); the file is relative to the extension source root and outside that tree (`dist/tool-apple`), so the overlay copies no platform's file. The platform token is the release target triple, the same word the release asset uses:

  | platform token | the release asset |
  |---|---|
  | `aarch64-apple-darwin` | macOS arm64 |
  | `x86_64-apple-darwin` | macOS x86_64 |
  | `x86_64-unknown-linux-musl` | Linux x86_64, static |
  | `aarch64-unknown-linux-musl` | Linux arm64, static |
  | `x86_64-pc-windows-msvc` | Windows x86_64 |
  | `aarch64-pc-windows-msvc` | Windows arm64 |

  The installer matches the running machine's triple and copies that file with mode 755, so a source that lost the executable bit still runs; a test alone may set `CTX_PLATFORM` to another token, which no extension program reads. No line matching the machine refuses the whole install before any write, naming every platform the extension ships; a matching file absent from the extension source root refuses naming the file; an installed path colliding with a payload file refuses naming both. An `--as` alias moves the module folder, and the installer moves the installed binary with it, so the command, hook, or filter line keeps naming the file relative to the module folder. The installed binary stays machine local: the installer writes a root-anchored line for it into `.contexture/extensions/.gitignore` (the line `/<installed path>`), so a drawer tracked in git never carries it, and a fresh clone's bare install copies the clone machine's own file from the extension's source (a folder source or the cache). The uninstall removes the installed file, its record line, and its ignore line (a file changed after install is preserved and keeps its line). Build the Linux files static (musl): a glibc binary cannot run on Alpine or another busybox host.
- A driver extension (the catalog ships none; the test suite's fixture driver extension is the worked one) declares its driver name (`fixture`) and its storage format version (`1`), not a module: it ships no module file, so `ctx help` never lists a driver as a module; its driver part installs at `storage/drivers/<name>` (and covers an optional `config` schema file inside that folder, merged into `storage`, whose keys its install takes as `--driver-config=<key>=<value>`, and the optional driver hooks `hooks/prepare`, `finish`, and `cleanup`); installing the extension moves the record from posix into the driver and sets `storage.driver: <name>`, which resolves it through the extension tier, and uninstalling it moves the record back into posix (docs/the-engine.md, Moving a record between backends). A driver reaches a workspace only this way: the resolver finds the core posix driver and the installed driver extensions' drivers alone, so a workspace's own driver ships as a driver extension and installs from its extension source root path, and `storage.driver` is the installer's to write (`ctx store config` refuses a hand switch). The extension name may differ from the driver name: extension `storage-fixture` declares driver `fixture`. The driver's own `capability` answer carries its descriptor version (`5.0.0`) and contract 5 card (the six store names, `exact` first with optional faster modes after it, and the optional tokens), reporting only the plain facts of `storage.health`; the extension version and the storage format version are separate.
- The four version lines are distinct: the extension version (this manifest's `# version:`: install, upgrade, the generated law hash), the storage format version (a driver extension manifest's `# format:`: the shape of the data the driver stores, a database driver's schema version, such as a database's `user_version`; the manifest is never installed, so a driver that checks its format holds the same number as its own constant and a test keeps the two equal), the driver descriptor version (the driver's `capability`, `5.0.0` at contract 5, never checked), and the storage contract (`5` today): the store-only card that describes a driver's nature and posix exactly, the six store names with `exact` first and optional driver-registered faster modes after it, with the key pattern, declaration validation, exact search, and health verdict above the driver at the resolver's front door, and the record's rules in the unit module over the storage layer.
- The private reader `ctx _package <manifest> validate|summary|version|kind|parts|driver|format|category|pitch|when|os|needs|probe|binaries|tags|description` is the one parser (the engine answers it, and the installer, the extension list, catalog, and info read every manifest through the same reader); a manifest's lines read alike in LF and CRLF; the installer refuses an extension without a manifest and a malformed one, and `ctx extension info` prints a driver extension's `format:` line (`format` in its JSON, null for a feature extension). The reader refuses an unknown field, a duplicate field or part path, a bad part type or path, a feature/driver mismatch, a `# format:` line that is empty, zero, or anything but a positive whole number without a leading zero, a repeated one, one missing from a driver extension or present on a feature extension (each naming its line, as a `# driver:` line refuses), a module part in a driver extension, a `# binary:` path that is absolute, escapes the extension tree or the extension source root, names `.state`, carries an empty or dot segment, or lies outside a declared module part, a binary whose platform is not one of the six release triples, a duplicate binary line for one installed path on one platform, and a `# requires:` line.

The shipped catalog's shapes: `docs-discipline` (a module with its laws and its private grammar inside it, plus rhythms), `ast-doc-graph` (a module), `toolchain-filters` (a module declaring five filters and no command, silent and unlisted), `starter-rhythms` (rhythms only), and `git` (a module with its laws, no verbs); the `lane-isolation` folder is removed, with its subagent clauses in the lane module's laws and its git clauses in the git extension.

### The install and uninstall lifecycle hooks

A module may declare `# hook: install <program>` and `# hook: uninstall <program>` in its manifest: lifecycle hooks that own the module's work beyond the file overlay. They are declared programs, never verbs, and the engine never runs them at a point. A hook or a verb that runs its own module's verbs reaches them by the module's folder name, the installed name (a part hook's own folder, a hook's folder's parent, or for a verb the folder dispatch exports as `CTX_MODULE_DIR`), never by a literal, so an install under an alias runs it unchanged.

An extension is the extension-root overlay: its source mirrors `.contexture/extensions/` (the module folders, the driver folders, the rhythms), and its root carries the `manifest`, the README, the tests, and its reference material (the root overlay fragments and reference copies are never copied, though a part hook may apply an extension-root file; a module-owned asset rides inside its module folder). `ctx extension install <extension>` (a catalog name, a git URL, a GitHub source, an archive URL, or a folder path) runs the core's private extension installer, only on the human's explicit go at the act, which the verb never checks. Before any write the declarations print (commands, hooked events, filtered commands, needs, binaries, containers), and a re-install or update adds the changed set; the command is the go. The order:

1. read the extension `manifest` (a missing or malformed one refuses), check the `# os:` line and every `# needs:` line against this host (an unmet one refuses naming the need and what the machine has), read every module part's declared command, hook, and filter lines and refuse a bare program word the PATH lacks or the extension's needs do not declare (naming the word and the line to add), and refuse the collision classes before writing anything: a module name clash is not one (the newcomer is renamed automatically); the classes that refuse are a payload path outside `.contexture/extensions/`, a core path, an existing non-recorded file, a file another extension recorded, a storage root another installed module resolves to, kept data holds, or two modules of the extension share (an alias moves a module's root to the alias, so the refusal names `--as=<module>=<name>`), a re-install that would leave an installed module's data undeclared while it holds a key (an `--as` moving it, a version dropping it or its `data` file: uninstall with an answer first; a version that moves a staying module's storage root is not refused, so an extension moving its own root guards that move itself as the docs install hook does, since under posix the core moves no key between roots), a module data file the storage core cannot read, since its root cannot be checked (a data file of the extension rc 1; one of the workspace rc 2, a module this extension itself installed aside, so a re-install repairs its own copy; a kept declaration it cannot read rc 2 naming the extension that kept it and the one repair, installing that extension again), a driver name against the core `posix` driver (the one driver the resolver finds outside the extension root), a module name outside the module name rule (lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit, the namespace rule, since a module's namespace is its name), a malformed module manifest, a payload path that escapes or carries blanks, a declared part that is absent, a payload file outside the declared parts, a module folder not declared as a module part, a feature extension carrying a driver path, and a `# binary:` installed path colliding with a payload file; a `# binary:` line whose installed path is absolute, escapes, names `.state`, or lies outside a declared module part, whose file is absolute, escapes, or lies inside the extension tree, or whose platform is not one of the six release triples refuses at the reader, and an extension whose binary lines none match this machine refuses naming every platform it ships, before any write, as does a matching file missing from the extension source root; the feature extension's declared probe runs after those checks and before the overlay (1 refuses, 3 installs with a warning naming the partial line);
2. overlay every declared part into `.contexture/extensions/`, a module under the alias `--as=<module>=<alias>` names when given (its files land under `modules/<alias>/`, and its laws, hooks, namespace, and storage root take the alias, since a root its data file declares applies only under its own name), and copy the matching `# binary:` file to its installed path with mode 755, an alias moving it with its module; after the moves the installer writes each installed binary's root-anchored line into `.contexture/extensions/.gitignore`;
3. record every installed path with its mode and checksum under `.contexture/extensions/.state/<extension>.files` (the binary files included, so the uninstall removes them and a re-install is whole), plus a `law` line per installed law fragment (the compose's input), a `module <installed name> <original name>` line per installed module, and the extension, version, kind, and driver lines, with a `format <n>` line after the driver line for a driver extension; the record is written LF, and a record or a kept declaration's origin of CRLF lines (as a checkout may leave one) reads as its LF form;
4. run every installed module folder's declared `# hook: install` lines in manifest line order, modules in name order, after the overlay and the record;
5. recompose the generated law layer: every extension version and law fragment feeds its sources hash; a compose refusal surfaces loudly (the overlay and its record are in place, the law layer stale).

A driver extension carries no module part, so it never meets these part hooks; its install and uninstall move the record between posix and its driver instead, under the human's old copy answer and with the driver's own `prepare`, `finish`, and `cleanup` hooks inside its driver part, a failure through the move's check unwinding the whole run, files included (docs/the-engine.md, Moving a record between backends).

Two extensions may carry a module of one name: the second install renames the newcomer `<extension>-<module>`, within the module name rule, says the chosen name, and records it, while the module already installed keeps its name, folder, commands, and refs; `ctx extension install <extension> --as=<module>=<name>` still overrides it (repeatable, one per module). When the automatic name breaks the module name rule or is already taken, the install refuses naming `--as=<module>=<name>` instead. A module's folder, commands, data namespace, and refs follow its installed name. Since a module's namespace is its folder's name and its scripts name no namespace, an aliased module needs no change to its code (and its `config` schema automatically scopes to `<alias>.*`), and `ctx <alias> <verb>` runs it. Every install also writes the extension's line into the workspace configuration (`.contexture/config`) through the configuration owner's locked writer (`config.lock`), `extension.<name>: <source> [--as=<module>=<alias>]...` (an automatic clash name rides as the same `--as=<original>=<installed>` flag, so a fresh clone's bare install reproduces it), the intent beside the install record as a manifest beside its lockfile, and the uninstall removes it; a bare `ctx extension install` installs every declared extension the record lacks, each with its declared flags, but the driver extensions, each left out with one line naming it since its install moves the record (a driver extension installs only by name, `ctx extension install <name>`, and `ctx extension list` keeps it declared and not installed), so a fresh clone reproduces its feature installs with one act (a configuration line is never a go: boot never installs from it, the bare install is itself the act the human approves; `ctx config load` excludes `extension.*`, which `ctx extension list` inspects). A re-install without `--as` keeps every alias the record's `module` lines hold; naming another alias moves the module, its old folder removed as stale. A re-install of the extension's recorded files is an update: changed files update, a file the new source drops is removed when unchanged and preserved (and kept recorded) when changed, and a folder the removals empty is pruned. An install into a read-only extension root refuses rc 2 and writes nothing; a collision refuses rc 1. A write that fails mid-install (a file that cannot be staged, moved, backed up, or recorded) rolls the install back whole and exits rc 2: every moved file is restored or removed, the record is restored, and every folder the install made is removed (and only those), so a failed fresh install leaves the tree as it found it and its retry proceeds.

The uninstall (`ctx extension uninstall <extension> [--keep-data|--delete-data]`, on the same go) first settles what happens to the extension's data. Each installed module that ships a `data` file, and each namespace the extension kept at an earlier uninstall, is counted through the configured driver; one that holds a key (or whose count fails) needs the human's answer before anything runs: `--keep-data` or `--delete-data` gives it ahead, a terminal (stdin and stderr both terminals) is asked once and re-asked on an unknown answer, and a run with no terminal (an agent's, or any run under `ctx run`) refuses rc 1 with one line naming the extension, each namespace with its key count, and both flags, writing nothing, so the agent relays the question and never picks the answer. An empty namespace is neither asked about nor kept, and either flag on an extension with no data changes nothing. Then the stashed extension `uninstall` hook runs, then every installed module folder's declared `# hook: uninstall` lines in manifest line order in ascending installed name order (so the order is last in, first out only between the two levels: the install runs the module hooks before the extension hook). Then the answer acts while each module's own `data` file still declares its namespace: keep retains each data carrying module's declaration (a byte copy of its `data` file, a changed one included and reported, beside its origin: the extension, its version, and the installed and original names) in the install record area under its installed name, so the storage core still declares, lists, and moves the namespace while no module serves it; delete removes every key of each namespace through the configured driver in bounded batches, and a delete that fails stops the uninstall rc 2 naming the namespace and the keys deleted so far (after the closing line of each namespace it already emptied), with no file and no record removed, so a rerun finishes. Then the recorded overlay files go, the record, and the law layer recomposes (a compose refusal surfaces loudly); one line per namespace closes the run, kept with its key count and the extension to install again, or deleted with its key count. A file changed after install is preserved and reported, never removed, save a kept module's `data` file, whose bytes the kept declaration holds.

Kept data returns with its extension: installing the same extension again installs each kept module under the name it was kept under (its alias restored, as a re-install keeps a recorded alias), takes the kept declaration back in the same install (a failed install leaves it in place), and the module's verbs read the kept keys; an `--as` naming another name for it refuses naming the kept one, and so does a version whose returning module carries no `data` file or stores under other roots than the kept declaration's (so its verbs could never read the kept keys), naming the version that kept it and the delete by name; a kept declaration the storage core cannot read is no such case, and the return repairs it: it is the one repair, since such a declaration lists no key, so `--delete-data` by name stops rc 2 naming it, and so does another data extension's install. `ctx extension list` prints one line per kept namespace (the extension that kept it, its key count, and the two ways forward), and `ctx extension uninstall <extension> --delete-data` deletes the kept data of an extension that is no longer installed by its name (`--keep-data` there changes nothing). Module verbs never reach kept data: no module folder holds it, so the doorway's identity check never answers its namespace, and only the storage core and the uninstaller name it, through the resolver.

A hook runs from the workspace root with stdin the null device and `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT` (empty when the uninstall names the extension alone), and `CTX_EXTENSION_VERSION` exported, plus its own module's tag: `CTX_MODULE`, the module's installed name (the alias under `--as`), and `CTX_MODULE_DIR`, its installed folder, each overwriting what the caller of `ctx extension` exported; a declared lifecycle hook runs its program directly, in any language, and an extension's `hooks/install`, its stashed `hooks/uninstall`, and a driver's hooks are found by presence and run directly when executable, by sh otherwise. The extension's own hooks (`hooks/install`, the stashed `hooks/uninstall`, the readiness probe) and a driver extension's driver hooks carry no tag: `CTX_MODULE` and `CTX_MODULE_DIR` are removed, never inherited, and `CTX_EXTENSION_NAME` is their identity. None of them holds another hook kind's variable or `ctx extension`'s private answers: `CTX_DIR`, `CTX_HOOK_POINT`, `CTX_SCRATCH_ROOT`, `CTX_PACKAGE_AS`, `CTX_PACKAGE_DATA`, `CTX_PACKAGE_OLD`, and `CTX_PACKAGE_DRIVER_CONFIG` are removed, and so is `CTX_PLATFORM`, the install's test seam, and so are `CTX_DRIVER`, `CTX_DRIVER_DIRECTION`, `CTX_DRIVER_OLD_COPY`, and `CTX_DRIVER_BACKUP` but on a driver hook, which sets its own (Hooks below holds every hook kind's environment). rc 0 is success, any other exit fails the install or uninstall, and a hook that cannot run (missing context, a refusal from its verbs) fails loudly rather than skipping. The module part hook is for the module's own data, never for the overlay: the worked notes extension's install seeds a welcome note through its own verb; the docs module's install writes no corpus doc and is a temporary guard of the one time corpus root move, refusing rc 1 under posix while the corpus is empty and a corpus doc still sits at the old `docs/<repo>/` place, so the installer stops rc 2 with the overlay and its record in place; its uninstall hook claims nothing about the corpus, which the core keeps or deletes on the human's answer (remove a single doc with `ctx docs remove`).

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
summary: task operations (add, list)
usage: ctx <name> task <subcommand> <args>
help: a line about every subcommand
subcommand: add declare a task
usage: ctx <name> task add <slug> --objective="..."
help: a line about add alone
subcommand: list list the tasks
usage: ctx <name> task list [--json]
```

A duplicate section (the first wins), a section named `help` (help is never a subcommand), a name breaking the slug rule, and a `help-from:` line inside a section (the verb's declaration serves every section) are ignored with one stderr line each, printed when the help renders or the subcommand is checked, never at discovery.

A file the manifest does not declare is private. Discovery ignores it and it never appears in help. Private files are how a module hides its implementation (see Wrappers). `help` is engine-owned: a command cannot be named `help`, and a verb carries no help handler of its own, since the engine answers a sole `--help` or `-h` after it and after each subcommand it declares.

A verb whose help is not fixed (a manual with the caller's names, a table read from its data) declares `help-from: code` in its help file and guards its help mode as its first statement after its function definitions, before any argument parsing or write. The engine runs the declared program in a process group of its own, with no argument, stdin from `/dev/null`, the workspace root as working folder, the dispatch exports and the module's installed name as `CTX_MODULE`, its own scratch root, and `CTX_HELP=1` with `CTX_HELP_MODULE`, `CTX_HELP_VERB`, and `CTX_HELP_SUB` (empty at the verb level, the subcommand's name below a section table). The contract of help mode: read no argument and no stdin, print the help on stdout only, write nothing (no record, store, corpus, or file write outside the scratch root, no hook point fired), leave no process behind, and return within 5 s, the engine's wall clock bound. The storage core refuses every mutating store method while `CTX_HELP=1`; a write that never reaches it (a direct file write, or a configuration write through a `config set` or `unset` verb) is bound by the contract alone. A shell verb guards with `if [ "${CTX_HELP:-}" = 1 ]; then <print>; exit 0; fi`; an awk verb with `BEGIN { if (ENVIRON["CTX_HELP"] == "1") { print ...; help = 1; exit 0 } }` and `END { if (help) exit 0; ... }`, since an exit in `BEGIN` still runs `END`. Keep the summary, usage, and help lines: they head the output and stand alone when the hook fails (a nonzero exit, no exit status, or the bound warns once on stderr; an exit 0 with empty stdout adds nothing). Any other `help-from` value is ignored with a warning at help time, never at discovery.

### Hook files

A hook is declared by a `# hook: <point> [block] <program> [<arg>...]` line in the module manifest, repeatable and run in manifest line order within the module; `block` right after the point makes a failure stop the point, and `install`, `uninstall`, and `upgrade` are lifecycle names the installer runs (the first two today, `upgrade` later). The seven points are named under Hooks. A module that declares no hook line runs no hook at that point.

### Filters

A filter is declared in the module manifest and its selection rules live in `filter-rules/<name>`; see Filters.

## Engine assembly

- Discovery roots: `.contexture/modules/` and `.contexture/extensions/modules/`. The workspace modules list first, then the extension modules, each root in byte order; an absent extension root is silent. The lookup finds the nearest `.contexture` folder holding the workspace configuration, walking up from the working folder, so `ctx` works from any directory below the workspace root.
- An extension module whose name collides with a workspace module, a builtin (`unit`, `run`), or a reserved name is warned and skipped: the engine never shadows silently. The extension installer renames a clashing newcomer instead, so an installed extension never meets it.
- `ctx help` lists every module that declares a command, with its summary.
- `ctx <module>` prints the module's help at rc0. `ctx <module> help` prints the verb table; `ctx <module> help <verb>` prints that verb's summary, usage lines, and help lines, then, for a verb declaring sections, its subcommands table and the line `detail: ctx <module> help <verb> <subcommand>`, then a declared hook's help mode output after one empty line.
- `ctx <module> help <verb> <sub>` prints the section's table: the first line `ctx <module> <verb> <sub>`, followed by `: <text>` when the section carries text, then its usage and help lines, then the hook's output run with `CTX_HELP_SUB=<sub>`; a name no section declares refuses rc 1 with the verb table on stderr.
- After any verb, awk or shell, a sole `--help` or `-h` prints the same bytes as `ctx <module> help <verb>` on stdout rc 0, and the verb never runs in its normal mode; `--help` or `-h` followed by anything refuses rc 1 with one line naming the sole form; a help flag further along reaches the verb, and a bare `help` after a verb is its slot's value. The same holds directly after a declared subcommand: a sole `--help` or `-h` prints the bytes of `ctx <module> help <verb> <sub>`. A verb whose help file carries only its summary prints that line; nothing is refused or warned at discovery.
- `ctx help --all` prints the top summary plus every module's block.
- A duplicate command name inside one manifest refuses at the manifest reader.
- Reserved names cannot be module names: the unit verb set (its twenty-one verbs plus `help`, so twenty-two names), plus `run`, `hooks`, `compose`, `extension`, `search`, and `config`, plus the retired record verbs (`append`, `amend`, `query`, `flip`, `drop`, `next`, and `resolve`), a static list in the engine so a retired name stays unclaimed and a call to it prints its replacement. A directory carrying one is refused at discovery with a warning and never listed; the builtin `unit`, `run`, `lane`, `rhythm`, and `store` directories are exempt.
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

Seven points ship:

| point | fires |
|---|---|
| `stamp` | after `ctx unit stamp` appends the new period's anchor |
| `task-landing` | after a `ctx unit task add\|start\|complete\|reopen\|drop` act lands (`task update` fires none); a refusal never fires |
| `close` | at the end of `ctx unit close` |
| `load-pre` | in the main form of `ctx unit load`, before the load map |
| `load-post` | in the main form of `ctx unit load`, after the load banner |
| `load-end` | in the main form of `ctx unit load`, once, on the last page, after the page body and the final load-complete line |
| `refresh` | after `ctx unit refresh` runs its board and audit |

Boot is not a point. The refs form of `ctx unit load` fires no load hooks. The docs module ships two handlers on these points: `task-landing` nudges a task when it starts, and `load-end` nudges the unit's in-progress tasks at the session load's end; the points are the unit module's, and a workspace without the docs module fires them silently.

Every hook runs with:

- cwd at the workspace root, and the caller's stdin, stdout, and stderr;
- its own identity, overwriting whatever the firing verb or the caller of `ctx _hooks` exported: `CTX_ROOT` (the workspace root), `CTX_BIN` (the engine: the drawer's entry when present, else the running ctx binary), `LC_ALL=C`, `CTX_MODULE` (its module's installed name, the alias under `--as`), and `CTX_MODULE_DIR` (its module's folder), so another module's load-end hook fired by `ctx unit load` sees its own module, never the unit module's;
- `CTX_SCRATCH_ROOT`: the firing verb's per verb scratch root, which the verb removes as its own; a direct run of the runner, or a caller whose exported value names no verb root under this workspace's scratch folder, gets one of its own, removed after the hooks ran;
- `CTX_HOOK_POINT` naming the point;
- none of another hook kind's variables: `CTX_DIR`, the extension hooks' `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT`, and `CTX_EXTENSION_VERSION`, `ctx extension`'s private `CTX_PACKAGE_AS`, `CTX_PACKAGE_DATA`, `CTX_PACKAGE_OLD`, and `CTX_PACKAGE_DRIVER_CONFIG`, `CTX_PLATFORM`, the install's test seam, and the driver hooks' `CTX_DRIVER`, `CTX_DRIVER_DIRECTION`, `CTX_DRIVER_OLD_COPY`, and `CTX_DRIVER_BACKUP` are removed;
- the point's context exported by the call site:

| point | context |
|---|---|
| `stamp` | `CTX_UNIT`, `CTX_ANCHOR` (the new anchor) |
| `task-landing` | `CTX_UNIT`, `CTX_ACT` (`add`, `start`, `complete`, `reopen`, or `drop`), `CTX_SLUGS` (the task) |
| `close` | `CTX_UNIT` |
| `load-pre` | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` |
| `load-post` | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` |
| `load-end` | `CTX_UNIT`, `CTX_LOAD_FORM=main`, `CTX_LOAD_PAGE` (the last page) |
| `refresh` | `CTX_UNIT` |

Order: module names in `LC_ALL=C` order first, then each module's hook lines in manifest line order.

What each hook kind's environment holds, beside the inherited rest:

| kind | identity | removed |
|---|---|---|
| point hook (`hooks/<file>`) | `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, its own `CTX_MODULE` and `CTX_MODULE_DIR`, `CTX_HOOK_POINT`, the point's context, `CTX_SCRATCH_ROOT` (the firing verb's, else its own) | `CTX_DIR`, every `CTX_EXTENSION_` and private `CTX_PACKAGE_` variable, every `CTX_DRIVER` variable |
| module part hook (`install`, `uninstall`) | `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT`, `CTX_EXTENSION_VERSION`, its own `CTX_MODULE` and `CTX_MODULE_DIR` | `CTX_DIR`, `CTX_HOOK_POINT`, `CTX_SCRATCH_ROOT`, the private `CTX_PACKAGE_` answers, every `CTX_DRIVER` variable |
| extension hook and readiness probe | `CTX_ROOT`, `CTX_BIN`, `LC_ALL=C`, `CTX_EXTENSION_NAME`, `CTX_EXTENSION_ROOT`, `CTX_EXTENSION_VERSION` | the same, and `CTX_MODULE`, `CTX_MODULE_DIR` |
| driver hook (`prepare`, `finish`, `cleanup`) | the extension hook's, plus `CTX_DRIVER`, `CTX_DRIVER_DIRECTION`, and `CTX_DRIVER_OLD_COPY` and `CTX_DRIVER_BACKUP` where the run sets them | the extension hook's, and every `CTX_STORAGE_` variable |
| filter (`awk -f`) | `COMPACT_EXIT` on its command line | `CTX_MODULE`, `CTX_MODULE_DIR` |

Failure policy:

- Default: a non-zero hook warns on stderr, the remaining hooks still run, and the point's exit code is unaffected.
- `block` on a `# hook:` line: its first failure stops the point and fails it rc1.

Hooks reach the engine through the dispatch environment; when `CTX_BIN` is unset or not executable (a script run standalone), call sites skip hooks silently, so workers stay usable outside `ctx`.

## Wrappers over private implementations

The pattern for a set of similar verbs: one private implementation file, one thin wrapper per verb.

- The private file carries no `# command:` line in the manifest, so discovery ignores it: it is not a verb, and it never appears in help.
- Every wrapper carries its own declarations and execs the private file with its act name as the first argument; argv and rc pass through.
- The rhythm module keeps the same shape with one twist: the rhythm rule (the two drawer roots and the builtin `authoring` body, the grammar) is the pure core's over what the shared loop reads (`base/crates/ctx-loop/src/rhythm.rs`), and its three verbs, `ctx unit record`, `ctx lane create`, and the board all answer through that one rule, so every caller shares it, the command line reads no rhythm file, and the unit module never parses one. The module ships no script.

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

The run module's own filters come first, then the workspace modules, then the extension modules, each root by name. When two filters claim one command line or signature, the first by that order serves and one stderr line warns, `[ctx: filter clash: <first> and <second> both claim: <what>; <first> serves, and run.filter-prefer settles it]`. `run.filter-prefer` in the workspace configuration is a space separated list of `<module>/<filter>` identities, the first listed claimant winning silently; write it through `ctx run config set filter-prefer '<list>'` (`ctx run config` serves `load`, `get`, `set`, `unset`, and `schema` over the core run schema, and the run module's own filters are `run/diff`, `run/list`, and `run/log`). The retired `priority` key is not a rules field: a filter-rules file carrying it is refused at that line and the filter claims nothing, so no filter takes over by itself. The builtin log filter remains the fallback. The directive is the POSIX extended regular expression the system awk reads from a string, over bytes (docs/the-engine.md names the subset). A declared filter runs its declared program with `COMPACT_EXIT` in the environment and no module tag or folder. The builtin three start no process. `ctx run --filter=<name>` resolves the builtin filters first, then the other modules in name order. A binary stream (a NUL byte in its first 8000 bytes) bypasses every filter, `--filter` included, so a filter never receives one.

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

   - Double a backslash by concatenation, never by a `gsub` replacement: `gsub(/\\/, "\\\\")` yields two backslashes under BWK awk, mawk, and gawk but one under busybox awk and `gawk --posix`, which breaks every escape that follows. The shipped encoders call a `bs_double` helper that splits on the backslash and rejoins with `"\\" "\\"`.
   - Write every escape by splitting and rejoining, never by a `sub` or `gsub` replacement carrying a backslash before another character: `gsub(/"/, "\\\"")` or `gsub(/\t/, "\\t")` writes the backslash under BWK awk, mawk, gawk, and Alpine's busybox, but Debian's busybox awk drops it and writes a bare quote or `t`. The shipped encoders split on the byte and rejoin with the literal (`n = split(s, P, /\t/); o = P[1]; for (i = 2; i <= n; i++) o = o "\\" "t" P[i]`); the governance project's awk replacement census (`tests/governance/awkrepl.awk`, run by `awk-census.test.ts`) keeps the form out of base, the workspace's ideas module, the extension module copies and hooks, the installer, and the tests.
   - Write a `split` separator as a regex (`/\//`, `/\t/`, `/\./`, `/\|/`), or as a bracketed string such as `"[\t]"` or `"[" SQ "]"` when it passes through a helper, never as a one-character string: BWK awk splits a value at its newlines too under a one-character string separator, while gawk, mawk, and busybox awk split at the character alone. Two one-character strings stay: a single space, the default field splitting on every awk (runs of blanks and newlines, the ends trimmed, so it differs from `/ /`), and a newline, which splits alike everywhere. Escape a dot and a bar: `/./` matches every character and `/|/` is an empty alternative. The governance project's awk split census (`tests/governance/awksplit.awk`, run by `awk-census.test.ts` beside the replacement census over the same files, `extensions/*/tests` left out) flags a separator written as a one-character string literal other than those two; a separator held in a variable or passed through a helper is beyond what it reads.
   - Spell a tab inside a dynamic regex string as `"\t"` (the string then holds a real tab), never `"\\t"`: busybox awk reads the escaped form inside a bracket expression as a backslash and a `t`.

3. `chmod +x` the declared program.
4. Prove it: `ctx help` lists the module; `ctx <name> help <verb>` renders the help file; `ctx <name> <verb> -h` prints the same bytes rc 0 with an empty stderr (a verb declaring `help-from: code` shows its help mode output below the table); for each section, `ctx <name> <verb> <sub> -h` prints the bytes of `ctx <name> help <verb> <sub>` and an undeclared word refuses rc 1; `ctx <name> <verb> ...` runs it.

### Add a hook

1. Declare it in the module manifest: `# hook: <point> [block] <program> [<arg>...]`, repeatable, in the order the point runs them.
2. `chmod +x` the declared program.
3. Probe at a real point: a stamp hook is the cheapest: run `ctx unit stamp <unit>` on a scratch unit and watch the side effect.

### Add a filter

1. Declare it in the module manifest: `# filter: <name> <program> [<arg>...]`, and write `filter-rules/<name>` with `command:` or `match:` and, when needed, `stream: merged`, `format-only:`, and `default: true`.
2. The program reads the stream on stdin and writes the reduced stream on stdout; its exit code is `COMPACT_EXIT` in the environment.
3. Probe the selection with `ctx run --filter=<name> <cmd>`, then the automatic path (`ctx run <cmd>` for command identity; a pipe for the signature). Watch stderr: a filter clash warning means another filter claims the same line; `ctx run config set filter-prefer` settles it.

### Add a whole module

1. `mkdir -p .contexture/modules/<name>/scripts` (or `.contexture/extensions/modules/<name>/scripts` for an extension module).
2. Write `module` with the summary, the version, the command, hook, filter and data-format lines, and the description block last; add `laws` when the module contributes law clauses and `data` when it stores module data.
3. Add a `help/<command>` file per command, a `filter-rules/<name>` file per filter, and the declared programs; declare `# hook: install` and `# hook: uninstall` when the module owns work beyond the overlay.
4. Packaged? Write the extension source root's `manifest` declaring the summary, the extension version, `kind: feature` (or `kind: driver` with a `# driver:` line and a driver part at `storage/drivers/<name>`), and one `# part:` line per part.
5. Prove it end to end: `ctx help` lists it; bare `ctx <name>` prints its help rc0; `ctx <name> help` lists the verbs; dispatch works; an unknown verb exits rc1 with the module help on stderr; `ctx _module .contexture/modules/<name>/module validate` and, when packaged, `ctx _package <extension>/manifest validate` are silent rc0; and, when it declares a data file, `ctx _data root`, `ctx _data fields`, and `ctx _data record-check <key> <forms>` answer from a program ctx started.

### Migrate a module to the declarations

A module written before v0.88.0 declares in script headers and presence files; the release reads only the manifest, its help files, and its filter rules. Walk it once, and let CHANGELOG 0.88.0 name the breaks:

1. Verbs: move each `# summary:`, `# usage:`, `# help:`, `# help-from:`, and `# subcommand:` block into a `# command: <verb> <program> [<arg>...]` line and a `help/<command>` file with those keys at column 0. A script's leading block then declares nothing; an undeclared script is private.
2. Hooks: move each `hooks/<name>` file carrying `# ctx-hook` into a `# hook: <point> [block] <program> [<arg>...]` line; `install` and `uninstall` are lifecycle lines, never points, and the hooks folder is no longer scanned.
3. Filters: move each filter file and its `# command` or `# match` header into a `# filter: <name> <program>` line and a `filter-rules/<name>` file (`command:`, `match:`, `stream: merged`, `format-only:`, `default: true`). Drop `# ctx-filter-priority: over` and the `priority:` field; a clash warns and `run.filter-prefer` settles it. The program may be any language; declare its interpreter or program in the extension's needs.
4. Manifest fields: keep `# summary:` when a command line stands (a commandless manifest may omit it), keep `# version:` as the module's own version, and keep the `# description:` block last. `# requires:` stays reserved and refused.
5. Extension declarations: replace a free-text `# needs:` with `# os:` and ranged `# needs: <program> [<range>] [(<version flag>)]` lines, move a `hooks/probe` file to `# probe: <program>`, and add `# binary: <installed path> <platform> <file>` for a ready made program. A clashing module name now installs as `<extension>-<module>`; check the extension line records the chosen name.
6. Settings: keep the `config` schema, declare `# config: owner` in the manifest, and delete the script verb that sourced `config-lib` for `config_owner_verb`. `ctx <module> config load`, `get`, `set`, `unset`, and `schema` then answer over the installed name.
7. Prove it: `ctx _module <folder>/module validate` is silent rc0, `ctx help` lists the module, `ctx <module> help <verb>` renders the new help file, and the module's tests run.

## Checklist

| check | command | expected |
|---|---|---|
| shell syntax | `sh -n <file>` on every sh verb and hook | silent rc0 |
| awk syntax smoke | `awk -f <filter> </dev/null` | parses and runs its BEGIN block |
| executable bits | `chmod +x <script> <hook> <install> <uninstall>` | the engine and the installer exec directly |
| manifest grammar | `ctx _module <module> validate` | silent rc0; a `# requires:` line, a duplicate field, an unknown field, a command without a summary, a bad command, hook, filter, data-format or config line, a description not last, or a text line (one opening with a blank included) refuses rc1 |
| manifest fields | `ctx _module <module> summary` / `version` / `description` / `commands` / `hooks` / `filters` / `data-format` | the values the engine and the compose read |
| extension manifest grammar | `ctx _package <extension>/manifest validate` | silent rc0; a missing summary, version, kind, or part, a bad kind, part, driver, category, or tags, a duplicate or empty field, a malformed description block not last, or a `# requires:` line refuses rc1 |
| extension manifest fields | `ctx _package <extension>/manifest summary` / `version` / `kind` / `parts` / `driver` / `category` / `pitch` / `when` / `os` / `needs` / `probe` / `binaries` / `tags` / `description` | the values the installer and catalog readers read (optional fields print empty when absent) |
| install hook | run it with `CTX_ROOT`, `CTX_EXTENSION_ROOT`, `CTX_MODULE`, and `CTX_MODULE_DIR` in a scratch workspace | rc0 and its effect observed; a second run leaves it unchanged |
| the doorway | `ctx _data root`, `fields`, `put`, `get --raw`, `record-check` from a program ctx started | rc0 and the answer shapes the doorway section states; the same call with `CTX_MODULE` unset refuses rc1 naming the tag |
| module listed | `ctx help` | the module name with its summary |
| module help | `ctx <module>` and `ctx <module> help` | rc0; the verb table |
| verb detail | `ctx <module> help <verb>` | the usage and help lines |
| verb help flag | `ctx <module> <verb> -h` and `--help` | rc0, empty stderr, the bytes `ctx <module> help <verb>` prints |
| subcommand help | `ctx <module> <verb> <sub> -h` and `--help` | rc0, empty stderr, the bytes `ctx <module> help <verb> <sub>` prints |
| unknown subcommand | `ctx <module> <verb> <unknown>; echo $?` | `1`, one line and the verb help on stderr |
| dispatch | `ctx <module> <verb> ...` | argv, streams, rc pass through |
| unknown verb | `ctx <module> <unknown>; echo $?` | `1`, module help on stderr |
| bare module | `ctx <module>; echo $?` | `0` |
| hook probe | run a real point, e.g. `ctx unit stamp` on a scratch unit | the hook's side effect observed |
| filter selection | `ctx run --filter=<name> <cmd>` | the filter selected, no filter clash warning |
| durable data | read every redirect and file command of the module (the governance durable write census holds the shipped ones) | each lands under `$CTX_SCRATCH_ROOT` (or `.contexture/tmp/`) or goes through a store function; anything else does not move with a driver switch |

## Worked examples

### the worked example extension: notes, from manifest to test

[`tests/fixtures/worked-package/`](../tests/fixtures/worked-package/README.md) is this guide's worked example: a feature extension that carries one module and nothing else. It is authoring material, never a catalog entry, and its test is the proof the checklist describes. Read it beside this page:

- `manifest`: the extension manifest, with the summary, the extension version, `# kind: feature`, the `# needs: sh` line, and one `# part: module modules/notes` line.
- `.contexture/extensions/modules/notes/module`: the module manifest, with the summary, the version, the `# command: keys`, `# command: put`, and `# command: show` lines, the `# hook: install sh {module}/install` lifecycle line, and the `# description:` block last.
- `.contexture/extensions/modules/notes/help/`: one help file per command, `keys`, `put`, and `show`, carrying the summary, usage, and help lines the engine renders.
- `.contexture/extensions/modules/notes/laws`: one `@append @laws` clause, the fragment the compose merges.
- `.contexture/extensions/modules/notes/data`: only `key: <owner>/<slug>`; the namespace is the module's folder name, `notes` (a `namespace:` line refuses), the root defaults to the namespace, and the suffix is empty.
- `.contexture/extensions/modules/notes/install`: the install program the lifecycle line names. The extension installer runs it after the overlay and the record; it seeds one welcome note through the module's own verb, reached by the hook's folder name so an aliased install seeds it too, and leaves a present note unchanged.
- `.contexture/extensions/modules/notes/scripts/`: the private `notes` implementation (undeclared, so it is not a verb) and the `put`, `show`, and `keys` programs the manifest declares. The implementation reaches the module's own store through `ctx _data` (`put`, `get`, and `list`) with no namespace, so no script names the configured driver, a storage path, or a storage library; the doorway serves the module's own namespace from `CTX_MODULE` and `CTX_MODULE_DIR`.
- `README.md`, `tests/`: the extension prose and the test; neither installs, and the extension source root carries no install script, since `ctx extension install` takes its root.

The test (`tests/notes.test.ts`, a vitest file) stages the shipped base in a sandbox, copies the extension into the sandbox's catalog, installs it there through `ctx extension install` with its extension source root path, and proves the manifests, the landed laws and data files, the install hook's seed, the notes roundtrip through the verbs, the malformed key refusal, the re-install's no-overwrite rule, and the uninstall asking for the notes, keeping them on `--keep-data`, and the re-install bringing the module back over them. It belongs to the `packages` vitest project, which also proves the extension installer itself; run it from `tests/`:

```sh
bun run test:packages
```

The extension shows the whole path the sections above describe: a module part under the extension root, a module that calls the doorway and never the driver, a declared install lifecycle program that uses its own verbs, and a test that stages the shipped core rather than the live drawer.

### the store module: generic data with no module of its own

The builtin `store` module (`.contexture/modules/store/`) keeps generic data with no module at all: where the notes extension needs a manifest, a data file, a laws fragment, an install hook, a private implementation, and three wrappers (139 lines across eight files, plus its extension manifest and test), a store container is one declaration, `ctx store put containers/notes --description="..." --minting=given --add-fields="body: required block"`, and its records are written, listed, checked, and searched through the store's own verbs, each write checked against the declaration. A module of your own still earns its keep where the data carries rules the store does not hold: a rule tying fields together, a never-delete rule, verbs beyond get, list, put, set, delete, check, and search. The store follows the same folder shape as any module: a module manifest, a laws fragment, a data file declaring `root: .contexture/store` and `key: <container>/<id>`, and no script, since its eight verbs answer in the binary: the declaration grammar, the typed record validator over the declaration (the storage crate's `fields`), and the record grammar all run in process, and the verbs never name a driver. The store's `config` verb is the storage configuration's one owner verb, its keys under `storage`. See [the engine guide](the-engine.md) for its verbs.

An extension may declare a container it owns in its manifest (`# container: <name> <declaration file>`): the install declares it with the extension as owner, the owner is a kept line `ctx store get` prints and no user write names (a user `ctx store set` or `delete` of an owned declaration refuses naming the extension), a name a live declaration holds refuses the install asking for `--as=container:<name>=<alias>`, and the uninstall's keep or delete answer covers it (keep leaves it live and owned; delete clears its records and leaves the declaration dropped with every id retired). The update preview prints a changed declaration's content and field diff, `ctx store check <name> --declaration=<file>` names the records a change would break, and an update that drops the line takes the same answer. See [the extensions guide](extensions.md#containers-an-extension-owns).

### ideas: a container promoted into a module of its own

This workspace's own idea dump, `.contexture/modules/ideas/`, is the store's counterpart: a container whose data carries rules the store does not hold, so it lives in a module. It is never shipped; its folder sits in the live drawer and stays tracked through `.gitignore` whitelist lines (`!/.contexture/`, `/.contexture/*`, `!/.contexture/modules/`, `/.contexture/modules/*`, `!/.contexture/modules/ideas/`, `!/.contexture/modules/ideas/**`), so its code is never lost while its data stays untracked in the drawer.

- `data`: `root: .contexture/ideas`, `key: <id>`, and the container's seven field lines, the first module use of the `field` line form: `what` (required block), `why` (optional block), `status` (optional line, one of `OPEN`, `PICKED`, `DROPPED`, default `OPEN`), `dumped` (optional line, default today), `picked_by` and `reason` (optional lines), `note` (optional block). The data reader checks them at every read, and every write goes through the doorway's typed record verbs. The root sits in the drawer beside the record and the store rather than at the module's default `ideas` at the workspace root, so the module folder holds code alone and stays tracked while the data stays untracked.
- `laws`: the module's law fragment under `@append @ideas`, composed into the generated layer: the dump is managed through the `ctx ideas` verbs, an idea lands as a light entry and is loaded on demand only through `ctx ideas get <id>`, never at boot, picking one up means bootstrapping the unit and picking the idea with that unit, and an idea is never deleted. The idea dump's law lives here alone; the workspace overlay carries no ideas line.
- `rust/`: the module's crate, one std-only binary. The manifest declares each verb on the same program, `# command: <verb> bin/ideas <verb>`, and the binary is a build output (the module's `.gitignore` keeps it out of the tracked tree), placed at `bin/ideas` on every host: the installed name the engine resolves exactly, never a host suffix.
- The binary reaches its records through `ctx _data`: one scan for the list read, `record-get` for one idea, `record-put` (create only) for an add, `record-set --if-match` for a pick, a drop, or a set, and `ctx _data search` for search. It keeps what the doorway does not: the owner get check of a ref (a `file#` path inside the workspace must exist; every other owner answers `ctx <owner> get`), the pairings, the OPEN-only moves, and no delete. Each added ref is checked by the binary itself: its shape through the doorway's ref list, its target through its owner's `ctx <owner> get` before the write; a removed ref is checked against the held refs alone, never its target. An add or a set whose write spans a block or ref actions reads and writes in more than one conditioned call, since the doorway takes one `--stdin` block per call; a concurrent conflict is reported rather than overwriting the other writer.
- The seven verbs, declared in the manifest and documented by their `help/<verb>` files, answer from that one binary. `list [--status=OPEN|PICKED|DROPPED] [--json]` is complete and uncapped, `OPEN` by default; `get <id> [--json]` is the shared get verb, so the address `ideas#<id>` reads through it; `add <id>` takes `--what` or `--stdin=what`, `--why` or `--stdin=why`, repeated `--ref`, and `--dumped`, and creates only (an id is unique whatever its case); `pick <id> --by=<unit>` and `drop <id> --reason=<text>` move an `OPEN` idea in one conditioned write; `set <id>` changes any field of any idea in checked writes (a set carrying a block or ref actions is more than one conditioned call), taking the store's set grammar (`--<field>=<line>`, one `--stdin=<field>` block of `what`, `why`, or `note`, `--unset=<field>`, and repeated `--add-ref` and `--remove-ref` applied in flag order), and never changes the id; `search` answers the shared search shape with rows of type `idea` reading `ctx ideas get <id>`.

The rules the store never carried are the module's own code: no delete verb exists, so an idea is never deleted (the module reaches only its own namespace, and the store's verbs reach only the store's containers); pick and drop keep the pairings, `picked_by` with `PICKED` and `reason` with `DROPPED`, so a pick without `--by` or a drop without `--reason` refuses naming the field, a pick or a drop of an idea that is not `OPEN` refuses `ERR_INVALID_TRANSITION`, and a stored field a move would leave beside the wrong status refuses `ERR_SCHEMA_VIOLATION`. Those rules bind the moves alone: `set` is the free edit, any field of any idea at any time with no status gate and no pairing check, so it may leave `PICKED` with no `picked_by` or a `reason` beside `OPEN`; only the write path's own checks run (`what` required, `status` one of its set) beside the module's value checks (no empty or blank value, a calendar date for `dumped`, each added ref's shape and target). Its test, `tests/engine/ideas.test.ts` in the `engine` project, stages the tracked folder into a sandbox and skips when the folder is absent.

### the storage core: not a module

The storage core at `.contexture/storage/` is not a module: `ctx help` does not list it, and it carries no verbs. It owns the driver resolver (`scripts/driver-resolver`, its dispatch holding the key gate and the storage moving freeze; the native ctx binary the build places there, with `.exe` on Windows, as at every placed path), the private `scripts/store-data` reader that validates a module's data file (in the workspace modules and the extension modules alike; the native ctx binary the build places there, its Rust sources in `base/Cargo.toml` and `base/crates/`, see the storage README's The native build), the one key rule, carried in process by the native resolver's dispatch gate, the native posix driver, and the native move engine (its test of a segment Windows cannot store as a file name runs in the driver's put and batch twin pass alone, for a leading run no live key holds, skipped for the storage move's own calls), the private `scripts/driver-behavior` test a driver meets, the private `scripts/store-clear` counter and deleter of one named namespace, the private move engine `scripts/store-move` (these three the native ctx binary the build places there) the extension installer drives to move every namespace from one driver to another (its preflight, verified copy, check after the switch, unwind, and retire, in [The engine](the-engine.md), The storage layer), and the posix driver at `drivers/posix/driver`, the same native binary placed there by the build. The unit verbs and the docs module reach the core resolver directly; the lane and store verbs answer in the binary too, over the record engine, the storage crate's validator, and the storage layer's one doorway, and the rhythm rule is the pure core's, over the shared loop's file reads (`base/crates/ctx-loop/src/rhythm.rs`), for its own verbs, the stamp check, and the board's closing line. The six store functions, the search schema, and the data file grammar are in [The engine](the-engine.md) (The storage layer); the core's README carries the contract.

### unit: the record engine

The builtin record engine, `.contexture/modules/unit/`. Its `data` file declares the record as one store value per artifact (the namespace is the folder name, `unit`): root `.contexture/units`, the deprecated fallback root `.contexture/sessions` (read after the root while units remain in it, and removed once the move or the sweep empties it), suffix `.md`, the variable-depth key `<unit>/<path...>`, and its document set as seven `unsearched` lines with no search schema (the state, the backlog, the knowledge, the journal, and each lane's recipe, journal, and report), so the storage layer's leftovers probe and sweep count exactly the keys the verbs read as documents. Its `module` carries one summary line; its twenty-one verbs are the binary's table, which carries each verb's help and answers every verb in process: the record's operations run in the native data program the build places at `.contexture/modules/unit/scripts/data` (`data.exe` on Windows, private, no summary), reached in process for a builtin verb and as the child a search fans out to and the sweep holds. Every answer renders in the binary; the module ships no verb script. Its folder keeps `module`, `laws`, `data`, and `README.md`; the lane and rhythm scripts that once reached the verb shell, the renderer, and the migration's suggest table answer in the binary now.

No verb is an awk script, and the rhythms are the rhythm module's (`ctx rhythm list`, `show`, `current`). `refresh` is the one composite verb: it runs the board and the audit and then fires the refresh point. The posix driver in the storage core (`base/.contexture/storage/drivers/posix/`) is the only code that touches the record's files. Off-path detail (the verb to function map, the helpers, the hook call sites) is in `.contexture/modules/unit/README.md`.

### run: the builtin filters

The builtin run module. It ships no folder and no module file: its three filters (`diff`, `list`, `log`) are carried in the binary and answer in process, with the command and signature patterns their files declared, so it is silent and unlisted in `ctx help`, yet its filters answer first. An ecosystem filter pack declares its filters in a module manifest with no command line: silent and unlisted.

## Payload

A module you add is workspace-owned: updates never touch it. The builtin `unit`, `lane`, `rhythm`, and `store` modules, the `run` builtin's three filters (carried in the binary), the storage core (with its `storage/config` schema), and the law sources ride the update payload under `.contexture/modules/`, `.contexture/storage/`, and `.contexture/laws/`; an extension's installed files live under the extension root and no update touches them. The source repository tracks the payload mirrored under `base/`, and an update applies it onto the live drawer byte for byte. Either way, keep `scripts/` and `hooks/` files executable. The classes and the sync mechanics live in `docs/the-engine.md` (The drawer layout) and `docs/adoption.md` (Payload classes and syncing).

## Where the rest lives

- Engine behavior: run guards, load paging, audit classes, the named looks: `docs/the-engine.md`.
- The record grammars (state, backlog, journal, knowledge): `docs/the-record.md`.
- Drawer layout, the three payload classes, and update mechanics: `docs/the-engine.md` (The drawer layout) and `docs/adoption.md` (Payload classes and syncing, Updating).
- Packaging a module as an extension for reuse or contribution: `docs/extensions.md`.
- Unit module internals: `.contexture/modules/unit/README.md`, off-path.
