# unit: off-path module map

Low-level maintainer notes for the core-shipped unit module. Main workflow surfaces teach
the record through `ctx unit`; nothing here is linked from boot, laws, `ctx help`, or the
top README.

## Module contract

`module` carries the discovery line and the package description:

```text
# summary: the unit module: the record's operations over the storage layer, one value per artifact
```

The engine discovers `.contexture/modules/unit/`, reads the summary for `ctx help`, and
takes the verb table from the binary, which carries every verb's help block and the verbs
that answer in process: `load`, `board`, `audit`, `entry`, `get`, `list`, `refs-to`,
`search`, `refresh`, `bootstrap`, `close`, `finding`, `objective`, `record`, `refs`,
`reopen`, `stamp`, and `task`. A verb file left in `scripts/*` (an extension-less file
with a `# summary:` header) is the implementation the binary has not replaced yet:
`diagnose`, `migrate`, and `transfer`. `scripts/data` carries no summary and is private: it
is the native data program the build places there, never a verb; the 21 verbs are the
record's public surface, and `ctx session` is retired (a line naming `ctx unit`).

The record operations live in the binary's record crate, split by the verb family they
serve: `engine` (the fetch, the stage, the commit, and each function's required
arguments), `model` and `text` (the item shapes, the canonical render, the payload
escape), `store` (the store doorway and the unit lock), the operations in `sessions`,
`entries`, `tasks`, `findings`, `lanes`, `refs`, `transfer`, `sweep`, `audit`, and
`migrate`, the text views in `views`, and the exact search in `search`. The verbs' argument
wire, their refusals, and their answer lines are the engine crate's `unit_verbs`, one
module per verb, with `wire`, `write_wire`, and `refs_wire` for what they share.

## Layout

```text
module            the summary, the version, the description (the law compose preamble)
laws              the sweep-consent law under @laws (no sweep that writes without the
                  human's word in the session, the dry run the one form run without it),
                  then the record clauses: @record, @journal, @backlog, @query,
                  @refresh, @close, @handoff (the law compose fragment)
data              the storage declaration (the namespace is the folder name, unit):
                  root .contexture/units, fallback_root .contexture/sessions, suffix .md,
                  key <unit>/<path...>, the document set as seven unsearched lines
scripts/<verb>    the 3 record verbs the binary has not replaced (sh), each sourcing
                  lib/verb.sh: diagnose, migrate, transfer
scripts/data      the record operations over the storage layer, and outside them
                  unit.migrate (the migrations behind migrate), unit.sweep (the
                  sweep behind migrate --sweep), and unit.transfer (the move
                  behind transfer): the native data program the build places
                  here (private), its code in the binary's record crate
lib/migrate.awk   the pointer rewrite: the tokenizer, the class table, the census, NOTE,
                  run by unit.migrate for ctx unit migrate; its suggest classes are also
                  the write refusals' full addresses, which the binary ports in refs_wire
lib/verb.sh       the shared verb shell of the three remaining scripts: the payload wire,
                  the call, the rendering
lib/render.awk    the renderer the three remaining scripts use (the transfer and migrate
                  views); the binary renders every other view itself
```

## The sections below

The behavior sections below were written over the shell implementations, and they name its
functions. The rule each states is the record crate's for the verbs that answer in process:
the engine's fetch, stage, commit, and lock; the record root move the storage layer's batch
does; the deprecated root notice `wire::call` reports; the leftovers nudge `list` runs; the
ref check `refs_wire`; and the exact search `search`. They are the shell's, unchanged, for
the three verb scripts left.

## The artifact model

One store value per artifact file, the keys `<unit>/state`, `<unit>/backlog`,
`<unit>/knowledge`, `<unit>/journal`, and `<unit>/lanes/<lane>/<recipe|journal|report>`,
mapped by the data file to `.contexture/units/<unit>/<artifact>.md` (a unit not yet moved read
from the fallback root, `.contexture/sessions/<unit>/<artifact>.md`). The values are the
current file shapes, so the record order, the preambles, the anchors, the opaque items,
the legacy shapes, and the positional liveness survive unchanged. The storage layer is the
configured driver; the module never names it.

The data program answers the record operations: session (`create`, `list`, `active`, `load`,
`refload`, `board`, `audit`, `stamp`, `objective`, `refs`, `close`, `reopen`, `units`,
`refs_to`), task (`add`, `update`, `start`, `complete`, `reopen`, `drop`, `list`,
`get`), entry (`record`, `get`, `list`, `closure`), finding (`add`, `update`,
`supersede`, `drop`, `get`, `list`), and lane (`create`, `record`, `write_report`,
`get`), plus `search.query`. `capability` and `storage.health` stay the driver's, and so
do the posix driver's `storage.leftovers`, which `diagnose --leftovers` reads through the
storage layer's library (`store_leftovers`) for the unit namespace, and `storage.sweep`,
which `migrate --sweep` runs through `store_sweep`. The data file declares the record's
documents as seven `unsearched` lines and no search schema: the state, the backlog, the
knowledge, the journal, and each lane's recipe, journal, and report, the documents every
verb reads (the module's own exact search reads the canonical render, never a schema); so
the probe and the sweep count exactly the keys the verbs read as documents, and every other key the pattern admits
(old lane scratch written as `.md` files under a unit, say) as a key outside the document
rules.

The reads of one unit fetch the exact keys with `store.get` (state, then the named
backlog, journal, and knowledge), no list: a part the storage layer does not hold is absent, and
the unit's absence is the same `ERR_ENTITY_NOT_FOUND` line the held probe answered. Only
the lane reads and `search.query` take `store.list <namespace> "<unit>/"` to discover the
lane artifacts, and the all-unit reads (`session.list`, `session.active`, `session.units`)
read every unit's state (the listing also its journal, resolved in one pass), while
`session.refs_to`, answered by the record crate's refs module, reads every state, then
every artifact of each unit in its scope (the active units, or every unit under `all`) and
lists the REF and REFS values naming its target; the cross-unit reads (`session.load`, `session.refload`) read the named units'
state, backlog, knowledge, and journal. `session.load` reads the state once, captures its
ref_sessions, then adds the parts without a second state read. `session.active` reads
every state, then each ACTIVE unit's backlog only, never a journal, so the derived move
comes from one data-script pass; a non-ACTIVE unit answers its state fields alone, its
derived fields null. The scan is not the record's read path.

Every read that needs several keys asks them in one batched `store.get` through the
library's `store_get_into`: one unit's state and parts, a unit's listed artifacts, every
unit's state, the ACTIVE units' backlogs, the listing's journals; a lone key keeps the one
key read. A refused or short batch replays its keys one key read at a time in the order
the one key reads took (a unit's state first, so a unit the storage layer does not hold refuses
before any part is read), so a refusal is the very line the one key reads printed, and a
key absent from the batch reads absent exactly as its one key read did.

A write fetches under the unit lock (`.contexture/tmp/locks/unit/<unit>.lock`), stages the
changed artifacts with the record engine, and lands them through one `store.batch`, all or
none. Each staged value enters the batch through the storage core's encoder, `store-b64`,
found beside the library the data script loaded, its exit code read: it answers a value only
when it read the staged file whole, so a failed or short read refuses the write rc 2
`ERR_STORAGE_WRITE` naming the key (`cannot encode the staged value of '<key>': its encoder
did not read it whole`) before the batch, nothing written; the module keeps no encoder of
its own. The multi-key writes are the batch's: `session.create`
the four fresh artifacts, `task.start` the backlog alone (the state no longer holds a
next action), `task.complete` and
`task.drop` the backlog and the journal, `session.stamp` and `session.objective` the state
and the journal,
`lane.create` the recipe and the lane journal, `lane.record` the lane journal, and
`unit.transfer` every artifact it changes in two units under both unit locks. The driver's
namespace-scope batch lock (`store-unit.lock`, taken inside the unit lock at the commit)
serializes the batches; the unit lock serializes the read to the commit, the single-user
trade named. The unit locks keep their own folder (`locks/unit/`) beside the drivers' flat
`locks/store-<namespace>.lock`, so no unit name can meet a namespace lock: a unit named
`store-unit` or `store-docs` locks like any other.

The lock folder carries its holder's pid. A waiter polls every 0.1 s: it removes a lock
whose pid is gone at once, gives a pid-less lock ten polls of grace, and refuses a live
holder rc 2 `ERR_STORAGE_LOCKED` after 600 polls, 60 s of sleep (each poll adds its own
processes, so the wait measured 82 s at a load of 4.5); where `sleep` refuses a fraction,
a poll sleeps 1 s and counts as ten, so the sleep still totals 60 s. The recovery clears
every dead holder, so the wait exists only to bound a live one, busy or hung (a stopped
process, a holder blocked on its input, a pid reused by another process), turning an
endless wait into a named error. Its size is measured on a 1 MB unit:
six writers arriving at once (five lanes and their dispatcher) wait at most 6.8 s on
posix and 29 s on a slower store driver (a database driver, measured while its writes
still derived search documents) with four more writers busy on other units, eight writers 9.3 s and 42 s, so the 60 s floor holds a margin over that need, while the error still surfaces
inside an agent's two-minute command budget at a moderate load; the driver's namespace
lock waits the same 600 polls. Writers looping without pause can starve one waiter past
any bound, since the polling lock keeps no queue.

## The record root move

The data file declares the root `.contexture/units` and the fallback root
`.contexture/sessions`, the root releases before the move wrote. The posix store reads a
unit from the root first, then from the fallback; nothing else in the module knows the
folders. The move is the storage layer's own: `u_commit` makes its one `store.batch`, as before
the move, and the posix driver, inside that call and under the namespace lock it already
holds, moves the unit's folder from the fallback to the root by one rename before it
writes, so a unit moves whole at its first landing write and a write stays one store call.
The move that empties the fallback root removes that folder in the same call, while a
fallback root still holding any entry stays, with nothing printed either way.
A unit both roots hold refuses the write with the storage layer's batch line, re-framed as
`<function>: error: action 1 (put '<key>'): key prefix '<unit>/' is held in both roots of
namespace 'unit' (ERR_ENTITY_EXISTS)`, and nothing written. So only a landing write moves
a unit: a refused write, and every write to a CLOSED unit, refused before any store call,
moves nothing.

The storage layer prints one notice line on a rc 0 answer it served from the fallback; the data
script collects the rc 0 store stderr of `u_keys_all`, `u_keys_prefix`, `u_add_key`, and
`u_held` into the run's notice file and, only when the run ends rc 0 and after its
answer, prints its own line once:
`WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx unit migrate --all moves the rest when the human chooses`.
The line is the reminder, never an instruction to the agent: the sweep is the human's
choice. A refusal's stderr stays its one line, so every `head -n 1` reader of a refusal still reads
the refusal. A store call those four make, and `u_commit`'s `store.batch`, refuses through
one helper, `u_store_refuse`: the storage layer's refusal line (its first line opening
`<store function>: error: `, else a first line that is the resolver's own
`driver-resolver: ` line, whole) is re-framed with the record function's own name and
printed once, so an unreadable state reads `session.board: error: cannot read key
'<unit>/state' in namespace 'unit' (ERR_STORAGE_READ)` alone, the storage layer's code kept, the
rc as before (2 for a list, the storage layer's for a read or the batch), and the storage layer's own line
never reaches the verb; when the storage layer printed neither (nothing, or only a foreign line),
the record function prints the fixed line of its call instead, `the storage layer read failed
(ERR_STORAGE_READ)`, `the storage layer list failed (ERR_STORAGE_READ)`, or `the storage layer batch
failed (ERR_STORAGE_WRITE)`, so the one line always carries a code. The verb library relays the line in one place: `vb_relay` holds a succeeded
call's stderr in the verb's scratch, and the verb's exit prints it once, after the answer,
only when the verb ends rc 0; `vb_ok` relays through it in every verb that calls it (list
before its render), and audit, board, and diagnose call it after their render, so a verb
level refusal after a read (a load page out of range, a claim the report lacks, a unit no
other unit references) prints its line alone.
A verb that runs other verbs as its children holds their relays: refresh runs board and
audit each with a scratch root of its own and `VB_RELAY_HOLD` naming refresh's own held
relay, so a child ending rc 0 hands its held warning to that hold instead of printing it,
and refresh's exit prints the merged relay once, deduplicated, after its answer, only when
refresh ends rc 0.

`unit.migrate [--dry-run|--collect] <unit>...|--all` stands outside the record's operations: it
checks every named unit is held (or lists every unit by its state key under `--all`),
then per unit under its unit lock promotes it through `store.promote unit <unit>/` (asking
`store_has store.promote` once first; never under `--dry-run`) and rewrites its pointers
(`lib/migrate.awk` over every artifact value as stored, the census rows into the verb's
census folder, the changed values through one `store.batch`, no record operation, so a
CLOSED unit is reached), runs the residual scan `u_mig_residual` over what each unit is left
holding (its own awk, apart from the tokenizer: every token still holding an old pointer
form outside NOTE, CLOSES, and SUPERSEDES lines and `ref_sessions`, one row each into
`residual.tsv`, which the verb tallies by the census after's class for the same token on the
same line, trailing colons stripped on both sides, since the scan cuts a colon a census row
keeps), stops at the first refusal, re-framed as
`unit.migrate: error: unit '<unit>': <message>`, and answers
`{"promote":<bool>,"moved":N,"rewritten":N,"migrated":N}`, migrated counting the units
either migration changed; the sweep prints no warning. Under an address forward (the verb's
`--forward=<old prefix>=<new prefix>`, exported as `MG_FWD_OLD` and `MG_FWD_NEW`; the verb
refuses a malformed one before any read: `mg_prefix_ok` checks each side's full address
shape, a retired short form, a placeholder character (`<`, `>`, `*`, or `...`), and the
slash or hash it must end in, `mg_new_inside` a `file#` new prefix outside the workspace by
the write check's own rule, the verb library's `vb_path_inside`, then the overlap of the two prefixes), the verb first calls `unit.migrate --collect <unit>...|--all`, which reads the same units with no lock
and no write and appends each candidate token's forwarded address to `forward.cand` in the
census folder (`lib/migrate.awk` in its collect mode), answering `{"collected":N}`; the verb
checks each distinct address once through `vb_ref_state` and writes the answers to
`forward.tsv`, which the run's two engine passes read through `MG_FWD_CHECK`, and the
residual scan also lists a token still holding the old prefix. The engine tests a REF
value's first token ending in a colon for the forward without its colon, the colon going to
NOTE as the path rule sends it, and the path rule keeps its NOTE word for word when its
address is forwarded. The posix promotion removes the fallback
root its move empties, and an empty fallback root when it answers `none`, so `--all` over
a fully moved store prints `migrated: 0` and leaves no empty deprecated root (a store
listing no unit reaches no promotion, and its fallback root stays). `ctx unit migrate` is
its verb.

`unit.sweep [--dry-run] [--delete] <unit>...|--all`, outside the record's operations too, is the
sweep behind `ctx unit migrate --sweep`. Before any walk or write it reads the installed
unit declaration through the storage core's data reader (`store-data unit
--with-unsearched`, the reader the driver takes the document rules from) and refuses rc 1
`ERR_INVALID_ARGUMENT` unless it declares the state unsearched (`unsearched:
<unit>/state`), since without that line every unit's state is a key outside the document
rules, which the sweep would take (a partial payload sync, say); a declaration the reader
cannot answer refuses rc 2. Each named unit (one the storage layer holds), or with `--all` every
first key segment `store.list` answers in either root (a unit when it holds a
`<segment>/state` key, else a key segment outside the units), is swept under its unit lock
through `store_sweep --prefix=<unit>/` (that folder of both roots), then with `--all` the
top of each root through `store_sweep --loose`, so the two cover both roots whole; one
stamp (`--stamp=<YYYYMMDD-HHMMSS>-<pid>`, none for a dry run or a delete) names the run's
backup for every call. A segment whose keys the storage layer holds in both roots (a key of the
deprecated root that the root holds too, the answer's `shadowed_keys` of the fallback root)
refuses rc 1 `ERR_ENTITY_EXISTS` before anything of it is swept, the dry run alike, as the
migration's root move refuses such a unit (`u_sweep_twice`): a dry run reads the count from
its own answer, and a run asks a dry run of the segment first while the deprecated root is
walked (one answer showing it absent, undeclared, or not walked ends the asking). It
rewrites no ref and runs no other migration, so a CLOSED unit is reached. Each storage
layer answer lands in the folder the verb names (`SW_DIR`, the verb's scratch) as
`<n>.json`, one `sweep.tsv` line naming the segment's kind (`unit`, `prefix`, or `top` for
the top of the roots), its name, and the file; `SW_DIR/run` holds the run's stamp once the
sweep starts, a refused storage layer call writes `SW_DIR/stop` (the items it swept before
it), and the answer is `{"mode":"move|delete","dry_run":<bool>,"calls":N}`. The verb
renders each answer through the library's `store_sweep_text` (`summary` per line, labelled
`unit <unit>:`, `outside the units, key segment <segment>:`, or `outside the units:`, and
`close` once over them all). The first refusal stops the run naming the unit
(`unit.sweep: error: unit '<unit>': <the storage layer's message>`), the units swept before
it staying swept; the verb first prints, through `mg_sweep_partial`, the line of every
segment swept before it and one line with the run total swept before the stop (those
answers' items plus the refused call's own count) and the stamp: `stopped: swept <n> items
before the stop, moved into the backup stamped <stamp>`, `..., deleted with no backup
kept`, `stopped: nothing swept before the stop`, or `dry run: would stop after sweeping <n>
items; nothing written`; a refusal before the sweep starts (a bad argument, an unknown
unit, the state guard) prints its line alone. `--dry-run` takes no lock and writes
nothing. The verb runs the data script as a held child (`vb_call_held`: in the background
and waited for, so its trap runs at once): on a hangup, an interrupt, or a termination
`mg_sweep_stop` has `vb_stop_child` send the child and every descendant from one `ps`
snapshot a termination (a background child ignores an interrupt), wait for each to end at
its next step with its locks released, and kill any still running after 10 s, then prints
`migrate: stopped by a signal; ...` naming the run's stamp in the move form and exits 129,
130, or 143. Like the migrations, it prints no deprecated root warning.

`unit.transfer [--dry-run] <source> <target>`, outside the record's operations too, is the move
behind `ctx unit transfer`: the payload carries the selector lists `tasks`, `findings`,
`entries`, and `groups` and the pointer's `date` and `epoch`. It checks both units are held,
then reads every other ACTIVE unit lock free through `u_rt_rows` (the per unit body of
`session.refs_to`, the record crate's refs module with the source as its target) into the
rows the engine keeps for the moved addresses, so the dry run lists the same outside referrers. A run
then takes both unit locks in bytewise name order (`LC_ALL=C sort`): `u_lock` keeps its one
slot and body, the first lock's path moves to `U_LOCK2`, and `u_cleanup` frees both on every
exit, the timeout of the second while the first is held included. One manifest holds both
units whole (lanes too, since the forward reaches them), and `lib/ops.awk`
`f_unit_transfer` refuses (a CLOSED unit, an anchor that is not `A<N>`, a selection the source
does not hold or whose state forbids the move, a slug or NAME the target holds) or copies
each open entry to the target journal from its typed fields, moves each task and finding
(`item_lines` appended, `item_drop` from the source), forwards the exact moved addresses in
place over every artifact of both units (`fwd_art`, `fwd_line`: the exclusions of the
migration, an address character before or a slug character after never matching), and
appends the pointer entry to the source. `stage()` writes each artifact's unit as a third
stage manifest column and `u_commit` keys each put by it (a document line, which carries
none, keys by `U_UNIT`), so both units land in one `store.batch`, all or none. The answer is
`{"source","target","dry_run","tasks","findings","entries","pointer","forwarded","outside"}`;
`--dry-run` takes no lock and writes nothing.

The leftovers nudge tells the agent the sweep is due, at the boot read where it speaks to
the human: `ctx unit list` (every form, after a rendered answer; a refusing render exits
first) calls the verb library's `vb_leftovers_nudge`, which measures what the record's
storage holds beyond its documents at most once per period, the local calendar day. The
day's mark is one stamp in the drawer's scratch, `.contexture/tmp/unit-leftovers.stamp`
(the engine sweeps only its `verb.*` roots there), holding one line: `<YYYY-MM-DD> <items>
<bytes>` after a probe, `<YYYY-MM-DD> unknown` when the probe refused or walked no root,
`<YYYY-MM-DD> probing <pid>` while a listing probes, or `<YYYY-MM-DD> sweeping <pid>` while
a sweep runs. A sweeping mark holds the probe back only while its pid lives, whatever its
date (a sweep across midnight still holds it), so a mark whose verb is gone, or that names
no pid, reads as no mark; any other mark naming today holds it back, so a day costs one
probe whatever the listings. Otherwise the listing claims the day first (`<date> probing
<its pid>`, through `vb_stamp_put`: a temp file beside the stamp and one `mv`, refusing an
entry at the stamp's place that is no regular file), and a drawer that cannot keep the mark
probes nothing at all, so the throttle always holds; a claim a killed listing left still
holds the day. The probe is the library's `store_leftovers` over the unit namespace (the
caller lookup names it), flattened by the storage core's `json.awk` and summed through the
library's kinds table (`STORE_KINDS_AWK`): every kind of both walked roots, the keys
outside the document rules among them, with their bytes, so the counts are the sweep dry
run's closing counts. The count, or `unknown`, is written only while the stamp still reads
the listing's own claim, so a sweep's mark or clear, or another listing's claim, made while
it probed stands, and that listing prints nothing (the probe takes no lock, so a sweep may
run beside it). When the items are more than zero, one line joins the relay, so it prints
once after the answer and only on rc 0: `NUDGE: the record's storage holds <n> items
(<bytes> bytes) beyond its documents; the human's word comes first: tell them, show them
the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving
the leftovers into a backup or deleting them (--delete)` (`1 item` in the singular). It
names no path and writes nothing to the record. `ctx unit migrate --sweep`, a run and never
a dry run, writes `<date> sweeping <its pid>` through `vb_leftovers_mark` before its
`unit.sweep` call and removes the stamp through `vb_leftovers_clear` after it, and in its
stop trap when a hangup, an interrupt, or a termination stops it, so no listing probes
while the sweep runs and the next listing measures again, nudging a remainder or nothing; a
sweep killed outright leaves its mark, which reads as no mark once its pid is gone. The
load and every other verb carry no nudge: lanes boot by loading their unit, so a load
nudge would often be spent on a subagent.

## The ref check

A write's refs are full addresses, `<owner>#<path>` (`unit#<unit>/entry/<slug>`,
`unit#<unit>/task/<slug>`, `unit#<unit>/finding/<NAME>`,
`unit#<unit>/lane/<lane>/<recipe|journal|report>[/<SECTION or slug>]`,
`store#<container>/<id>`, `docs#<repo>/<slug>/<id>`, `file#<path>[#<symbol>]`). The binary's
`refs_wire` checks each in two steps before the storage call: `ok` refuses a compressed view
form, a retired short or legacy form naming its full address (the migration's suggest
classes, the same table `lib/migrate.awk` computes it from), and a value off the full
address shape (`ctx_record::engine::ref_shape_ok`, the storage library's `lib_ref_ok` rule);
then `exist` checks each target, a `file#` path by the core (inside the workspace it must
exist, outside it the shape alone counts, the symbol never; `inside` places the path, an
absolute one under the workspace root or a relative one never climbing above it, the one
rule the forward's `mg_new_inside` asks too) and every other owner through
`ctx <owner> get <path>`, refusing
`<verb>: error: ref '<ref>': target not found (ERR_ENTITY_NOT_FOUND)`,
`... owner '<owner>' is not installed (ERR_ENTITY_NOT_FOUND)`, or
`... owner '<owner>' has no get verb (ERR_ENTITY_NOT_FOUND)`. The owner is classed once per
verb run from the engine's own readers: a name the engine reserves is a builtin with no get
verb or no module at all and is never dispatched (`ctx run help get` would run a command),
any other from the drawer's listed modules and their verb tables, so only a ref target's
own `get` is started. A path starting with a dash reads target not found before any get,
since get would take it for an option; a ref given twice in one write is checked once. No
lock is held during the checks: the unit lock is taken inside the record engine, which
re-checks the shape of a payload's refs before that lock as a backstop for a direct call,
and `lane.create` reads the recipe before the lock and puts its REFS block items through
the same check. A value
already stored reads as it stands until `ctx unit migrate` rewrites it; `ctx unit load`
counts the unit's REF and REFS values a migration would still rewrite (`lib/migrate.awk`
in its check mode) and warns once after its answer while any remain.

## The search

`search.query --mode=exact` is the record rule over the canonical render (the preambles,
every item's canonical span, each lane; never the state) in record order, so a legacy value
answers the canonical text. `exact` is the storage contract's one mode: any other refuses
before any store call, rc 1 `ERR_CAPABILITY_UNSUPPORTED` naming `exact` as the answerable
mode. The exact read asks no held probe: the unit's listed artifacts prove it held, a unit
without its state refusing with the held probe's own line before any artifact is read.

The search verb, answered in process, lists the units through `session.active` (the default
scope its ACTIVE units, `--all` every unit, `--unit` one, the listing narrowed to that one
unit by `session.active <unit>`, so a one unit search reads no other unit's state), asks
`search.query` once per unit uncapped as a child of the binary at the data program's placed
path, and maps the merged rows onto the shared row shape in the binary (the container
derived in the module: `<unit>/backlog`, `<unit>/knowledge`, or `<unit>/journal`, a lane
row's the address form `<unit>/lane/<lane>/<recipe|journal|report>`; the address, the read,
and the closed label), applying the limit once.

## The tests

The vitest project `unit-record` (`tests/unit-record`, `bun run test:unit-record` from
`tests/`) proves the record logic once, on posix: the record compliance cases through this
data script over a staged store, the module's own cases (the canonical refs and the write
refusal, the file-pointer exemption, the legacy ref, the active listing, the per-unit
read), the audit classes, and
the record engine alone (`lib/canon.awk`, `lib/model.awk`, `lib/ops.awk`), held equal to
this data script for every dispatched function by a differential test, with the search,
render, and payload programs each tested alone. The vitest project
`unit-verbs` (`tests/unit-verbs`, `bun run test:unit-verbs`; `bun run test:unit` runs both
unit projects) proves the `ctx unit` and `ctx lane` verbs once, on posix: one file per verb
family, each over its own seeded snapshot built through the verbs, the REF, UTF-8, NUL,
newline, and carriage return matrices over every write path (now the binary's verbs, each
answer byte compared), the same matrices over the input matrix of `lib/verb.sh` for the
three scripts left, `reads-native` and `writes-native` running every verb of the module in
a drawer holding no script under failing sh and awk shims with an empty log, the record an
old consolidation fold left read from planted static bytes, and the fault cases (a
read-only store, an interrupted waiter, a killed writer, a held lock, concurrent writers,
and an encoder whose `od` fails or reads short under a write and under the pointer rewrite).
The record crate's own tests (`cargo test` from `base/`) hold the parity of its functions
and its views; the frozen v0.86.0 scripts were the differential's other side in the lanes'
scratch, and a write verb's answer is now pinned by both. The store fuzzer's
unit-shaped profile (`tests/drivers/store-fuzz.test.ts`) is the seeded differential proof of the
store calls the module makes across posix and the test suite's fixture driver.
