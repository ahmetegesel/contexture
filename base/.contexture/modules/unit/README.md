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
takes the verb table from the binary, which carries every verb's help block and answers all
21 verbs in process. No verb file is left in `scripts/*`: `scripts/data` carries no summary
and is private, the native data program the build places there, never a verb. The 21 verbs
are the record's public surface, and `ctx session` is retired (a line naming `ctx unit`).
The unit module keeps no shell library: the store, lane, and rhythm verbs answer in process
too, and their ref checks, views, and payload wire are the engine crate's `refs_wire`,
`wire`, `write_wire`, and the record crate's `views`.

The record operations live in the pure core crate (`ctx-core`), split by the verb family they
serve, with the shared loop (`ctx-loop`) fetching, taking the turn, landing, and telling the
hooks: the contract's types, `model` and `text` (the item shapes, the canonical render, the
payload escape), the stored text the core composes in `entry_text`, and the moved families'
decide and answer functions (the task verbs, the journal's record and reads, the finding
verbs, the unit's bootstrap, stamp, objective, refs, close, reopen, load, board, audit,
refresh, list, get, search, refs-to, diagnose, the lane's create, record, report, and show,
`unit.transfer`, `store check`'s leftovers probe and sweep, and `ctx unit migrate --sweep`'s plan
and segment calls, and `ctx unit search`'s shared helpers in `search.rs` with
`Function::SearchQuery`). The record crate keeps the data program's doors (`door`,
`tasks_door`, `entries_door`, `findings_door`, `transfer_door`, `sessions_door`,
`lanes_door`), the store doorway, and the renderer of refusals; the private record data
program's `search.query` and the `owner_query` module were removed. The verbs' argument wire, their refusals, and their answer lines are the
engine crate's `unit_verbs`, one module per verb, with `wire`, `write_wire`, and `refs_wire`
for what they share; the text views live in the engine crate's `views`.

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
scripts/data      the record operations over the storage layer, unit.transfer included:
                  the native data program the build places here (private), its code in
                  the binary's record crate, each moved family routing through the pure
                  core and the shared loop
```

## The sections below

The behavior sections below were written over the shell implementations, and they name its
functions. The rule each states is the record crate's and the engine's for the verbs that
answer in process: the loop's fetch, turn, and landing; the deprecated root notice the loop's
answer carries; the leftovers nudge `list` runs; the ref check `refs_wire`; and the
exact search `search`. The three shell-era migrations (the root move, the pointer rewrite,
and the residual scan) are not ported: `ctx unit migrate` serves `--sweep` alone and
refuses every other form naming v0.85.0.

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
`supersede`, `drop`, `get`, `list`), transfer (`unit.transfer`), and lane (`create`, `record`,
`write_report`, `get`). Every family routes through the pure core and the shared loop;
the data program refuses the removed private `search.query` as an unknown function; a door
lands a caller-supplied address unchecked and tells no
hook, as it answered before the loop; a lane create's raw recipe is stored byte for byte and its
REFS block items are shape-checked, never asked of an owner. `capability` and `storage.health` stay the driver's, and so do the
posix driver's `storage.leftovers`, which the `ctx unit list` nudge and `ctx store check
--leftovers` read through the loop's upkeep for the unit namespace, and `storage.sweep`, the
upkeep call the loop carries after `ctx store check --leftovers --sweep`'s landing and after
each `ctx unit migrate --sweep` segment's. The data file declares the record's
documents as seven `unsearched` lines and no search schema: the state, the backlog, the
knowledge, the journal, and each lane's recipe, journal, and report, the documents every
verb reads (the module's own exact search reads the canonical render, never a schema); so
the probe and the sweep count exactly the keys the verbs read as documents, and every other key the pattern admits
(old lane scratch written as `.md` files under a unit, say) as a key outside the document
rules.

The reads of one unit fetch the exact keys with `store.get` (state, then the named
backlog, journal, and knowledge), no list: a part the storage layer does not hold is absent, and
the unit's absence is the same `ERR_ENTITY_NOT_FOUND` line the held probe answered. Only
the lane writes' and the lane reads' fetches take `store.list <namespace> "<unit>/"` to
discover the lane artifacts (and `ctx unit search` reads its scope from the namespace listing in one
batched group), and the all-unit reads (`session.list`, `session.active`, `session.units`)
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
record store's `get_many`, the multi-key read the `ctx _data` doorway's get also offers a
module's programs: one unit's state and parts, a unit's listed artifacts, every
unit's state, the ACTIVE units' backlogs, the listing's journals; a lone key keeps the one
key read. A refused or short batch replays its keys one key read at a time in the order
the one key reads took (a unit's state first, so a unit the storage layer does not hold refuses
before any part is read), so a refusal is the very line the one key reads printed, and a
key absent from the batch reads absent exactly as its one key read did.

A write takes the unit's turn through the shared loop (the lock under
`.contexture/tmp/locks/unit/<unit>.lock`), which fetches before the prefix listing and lands
the plan's writes through one `store.batch`, all or none; the batch's values are the plan's own
bytes, the plan built in the core. A write whose batch the storage layer refuses changes
nothing; a failed storage call is the core's refusal carrying that call's code and line, never
an absent key. The multi-key writes are the batch's: `session.create`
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
`WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx migrate moves the rest when the human chooses`.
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
failed (ERR_STORAGE_WRITE)`, so the one line always carries a code. The unit module's one helper relays the line in one place: `unit_verbs::wire::call` returns a succeeded
call's stderr in its answer, and the verb's exit prints it once, after the answer,
only when the verb ends rc 0; `wire::ok` relays through it in every verb that calls it (list
before its render), and audit, board, and diagnose print it after their render, so a verb
level refusal after a read (a load page out of range, a claim the report lacks, a unit no
other unit references) prints its line alone.
A verb that runs other verbs as its children holds their relays: refresh runs board and
audit, takes each answer's relay, and prints the merged relay once, deduplicated, after its
answer, only when refresh ends rc 0.

`unit.migrate` is not native, and neither is its pointer rewrite: the root move, the
rewrite, the census, the residual scan, and the `--forward` pass stay on v0.85.0 (AMEND
decision 1; `record/src/migrate.rs` left git with them). `ctx unit migrate`, the verb in
`engine/src/unit_verbs/migrate.rs`, refuses every form but `--sweep` rc 1:
`migrate: error: the root move and the pointer rewrite stay on v0.85.0; the native ctx
serves ctx unit migrate --sweep alone (ERR_INVALID_ARGUMENT)`. It parses the script's flags
in its order first and refuses exactly as the script did: a repeated `--dry-run`, `--sweep`,
or `--delete` as an unknown option, a second `--forward` naming its one use, `--delete`
without `--sweep`, `--sweep` beside `--forward`, a malformed forward (its shape, a retired
short form, a placeholder character, neither a slash nor a hash at its end, a `file#` new
prefix outside the workspace, and two prefixes where one starts with the other), a bare
call's usage, and a malformed unit or extra argument. The ref check's suggest classes are
shared with `refs_wire`, which the lane verbs call in process for their own write refusals.

`ctx unit migrate --sweep [--dry-run] [--delete] <unit>...|--all` is the sweep, one job per
segment through the pure core and the shared loop; the verb front is
`engine/src/unit_verbs/migrate.rs`. Before any walk or write it checks the installed unit
module's data program (`migrate: error: the unit module data script is not installed
(ERR_DRIVER_NOT_FOUND)`, rc 2) and reads the installed unit declaration through the storage
core's data reader (`store-data unit --with-unsearched`), refusing rc 1
`ERR_INVALID_ARGUMENT` unless it declares the state unsearched (`unsearched: <unit>/state`),
since without that line every unit's state is a key outside the document rules, which the
sweep would take; a declaration the reader cannot answer refuses rc 2. The plan call
(`Job::SweepPlan`, a read, no turn) reads each named unit (one the storage layer holds), or
with `--all` every first key segment `store.list` answers in either root (a unit when it
holds a `<segment>/state` key, else a key segment outside the units), and answers the
segments with Top last. Each segment is one write job (`Job::SweepCall`) whose plan writes
nothing and carries one upkeep call, `storage.sweep --prefix=<unit>/` (or `--loose` for Top),
with its args in today's order: `--dry-run` then `--delete`, or `--delete` then
`--stamp=<YYYYMMDD-HHMMSS>-<who>`, then the prefix; the loop carries the upkeep after the
landing and before the answer, and the app prints from the answer. The stamp is the date and
time the command read at its start and the caller's identity handed in, none for a dry run or
a delete. A segment's turn is its unit's, taken by the loop around the call, none for Top, for
a key segment whose name breaks the unit rule, or on a dry run. A segment whose keys the
storage layer holds in both roots refuses rc 1 `ERR_ENTITY_EXISTS` before anything of it is
swept, the dry run alike; a run asks a dry run of the segment first (`Job::SweepGuard`, a dry
upkeep of its own with the segment's turn) while the deprecated root is walked. It rewrites
no ref and runs no other migration, so a CLOSED unit is reached. The app keeps the per-unit
line of every swept segment (`unit <unit>:`, `outside the units, key segment <segment>:`, or
`outside the units:`) and one closing line over them all: the first refusal stops the run
naming the unit, the units swept before it staying swept, after the lines of every segment
swept before it and one stopped line with the run total and the stamp (`stopped: swept <n>
items before the stop, moved into the backup stamped <stamp>`, `..., deleted with no backup
kept`, `stopped: nothing swept before the stop`, or `dry run: would stop after sweeping <n>
items; nothing written`) or, before the sweep starts, its line alone. No work folder carries
the answers: the command accumulates each segment's answer and item count in memory, and no
`run`, `stop`, `sweep.tsv`, or numbered answer is written. The leftovers mark,
`.contexture/tmp/unit-leftovers.stamp`, reads `<YYYY-MM-DD> sweeping <who>` while the run
holds it; the command writes it before the declaration read and lifts it on every exit and in
the handler. The loop registers the resolver child in flight, so a hangup, an interrupt, or a
termination reaches it at once: the handler stops it, waits up to 10 s for it to end with its
locks released, kills it, prints `migrate: stopped by a signal; ...` naming the run's stamp in
the move form, and exits 129, 130, or 143. Like the migrations, it prints no deprecated root
warning. The data program's `unit.sweep` form is gone; a caller of it meets the unknown
function refusal, and no shipped extension called it.

`unit.transfer <source> <target> [--dry-run]` is the family's move: the verb front is
`engine/src/unit_verbs/transfer.rs`, the decision and the answer live in the core's
`transfer.rs` (`Job::Transfer`), and the shared loop takes both unit turns before the first
read in bytewise name order, none on a dry run, and lands the plan's one batch. The verb
checks each selector's shape and the two unit slugs, refuses the same unit twice and an empty
selection, then hands the selector lists `tasks`, `findings`, `entries`, and `groups` with the
pointer's `date` and `epoch` in. The decision checks both units are held and open, reads every
other ACTIVE unit's artifacts for the outside referrers, and refuses (a CLOSED unit, an
anchor that is not `A<N>`, a selection the source does not hold or whose state forbids the
move, a slug or NAME the target holds) or plans each open entry's copy to the target journal
from its typed fields, each task and finding moved (its lines appended, the item dropped from
the source), the exact moved addresses forwarded in place over every artifact of both units
(an address character before or a slug character after never matching, the state's
ref_sessions, repos, status, and current_anchor lines and a non-document artifact's NOTE,
CLOSES, and SUPERSEDES lines skipped), and the pointer entry appended to the source, in one
batch, all or none. The pointer's stored text lives in the core's `entry_text`. The answer is
`{"source","target","dry_run","tasks","findings","entries","pointer","forwarded","outside"}`,
rendered by `views::v_transfer`; the data program's `unit.transfer` routes the same job
through the loop's door. `--dry-run` takes no lock and writes nothing.

The leftovers nudge tells the agent the sweep is due: `ctx unit list` (every form, after a
rendered answer; a refusing render exits first) calls the native list verb's nudge, which
measures what the record's storage holds beyond its documents at most once per period, the
local calendar day. The day's mark is one stamp in the drawer's scratch,
`.contexture/tmp/unit-leftovers.stamp`, holding one line: `<YYYY-MM-DD> <items> <bytes>`
after a probe, `<YYYY-MM-DD> unknown` when the probe refused or walked no root,
`<YYYY-MM-DD> probing <pid>` while a listing probes, or `<YYYY-MM-DD> sweeping <pid>` while
a sweep runs. A sweeping mark holds the probe back only while its pid lives; any other mark
naming today holds it back, so a day costs one probe whatever the listings, and a drawer
that cannot keep the mark probes nothing at all. The probe is the storage layer's
`storage.leftovers` over the unit namespace, summed through `views`' kinds table, so the
counts are the sweep dry run's closing counts. The count, or `unknown`, is written only
while the stamp still reads the listing's own claim, and when the items are more than zero
one line joins the relay: `NUDGE: the record's storage holds <n> items (<bytes> bytes)
beyond its documents; the human's word comes first: tell them, show them the dry run ctx
unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers
into a backup or deleting them (--delete)` (`1 item` in the singular). It names no path.
`ctx unit migrate --sweep`, a run and never a dry run, writes `<date> sweeping <its pid>`
before its sweep and removes the stamp after it, and in its stop handler, so no listing
probes while the sweep runs and the next listing measures again; a sweep killed outright
leaves its mark, which reads as no mark once its pid is gone. The load and every other verb
carry no nudge.

## The ref check

A write's refs are full addresses, `<owner>#<path>` (`unit#<unit>/entry/<slug>`,
`unit#<unit>/task/<slug>`, `unit#<unit>/finding/<NAME>`,
`unit#<unit>/lane/<lane>/<recipe|journal|report>[/<SECTION or slug>]`,
`store#<container>/<id>`, `docs#<repo>/<slug>/<id>`, `file#<path>[#<symbol>]`). The binary's
`refs_wire::ok` checks each for the verbs that walk their own targets (the journal record and
the finding writes) before the storage call: `ok` refuses a compressed view
form, a retired short or legacy form naming its full address (the migration's suggest
classes, the table `refs_wire` computes it from), and a value off the full
address shape (`ctx_record::engine::ref_shape_ok`, the native ref-shape check);
then `refs_wire::exist` checks each target, a `file#` path by the core (inside the workspace it must
exist, outside it the shape alone counts, the symbol never; `inside` places the path, an
absolute one under the workspace root or a relative one never climbing above it, the one
rule the forward's `mg_new_inside` asks too) and every other owner through
`ctx <owner> get <path>`, refusing
`<verb>: error: ref '<ref>': target not found (ERR_ENTITY_NOT_FOUND)`,
`... owner '<owner>' is not installed (ERR_ENTITY_NOT_FOUND)`, or
`... owner '<owner>' has no get verb (ERR_ENTITY_NOT_FOUND)`. The task verbs and the lane
writes keep the same `ok` shape check and then ask each target through the shared loop's
walk after the turn. The owner is classed once per
verb run from the engine's own readers: a name the engine reserves is a builtin with no get
verb or no module at all and is never dispatched (`ctx run help get` would run a command),
any other from the drawer's listed modules and their verb tables, so only a ref target's
own `get` is started. A path starting with a dash reads target not found before any get,
since get would take it for an option; a ref given twice in one write is checked once. No
unit lock is held during the checks that run in the app; on the moved path the loop takes
the turn first, and the core shape-checks a data door's payload refs after it as a backstop
for a direct call, its addresses answered as seen; a lane create's raw recipe has its REFS
block items put through the same shape check. A value
already stored reads as it stands until `ctx migrate` rewrites it; `ctx unit load`
counts the unit's REF and REFS values a migration would still rewrite (the verb's own
`old_ref_count` over the record's kept classes) and warns once after its answer while any
remain.

## The search

`ctx unit search` is the record rule over the canonical render (the preambles, every item's
canonical span, each lane; never the state) in record order, so a legacy value answers the
canonical text. `exact` is the storage contract's one mode: any other refuses before any
store call, rc 1 `ERR_CAPABILITY_UNSUPPORTED` naming `exact` as the answerable mode. The
exact read asks no held probe: the unit's listed artifacts prove it held, a unit without its
state refusing with the held probe's own line before any artifact is read. The line-match
kernel is shared with the store's exact search: `ctx_core::store_rule::search` holds the
query's ASCII fold, the column-0 `#` skip, the snippet trim of blanks, label, colon and one
outer quote pair, and score 0 (`ExactMatcher`), while the shared helpers in
`base/crates/ctx-core/src/search.rs` keep the record-specific canonical render,
attribution, fixed section order, state exclusion, entity filter, limit and wire bytes, and
`Function::SearchQuery` names their refusals under the `search.query` label. The private
record data program's `search.query` and the `owner_query` module were removed.

The search verb, answered in process, lists the units through `session.active` (the default
scope its ACTIVE units, `--all` every unit, `--unit` one, the listing narrowed to that one
unit by `session.active <unit>`, so a one unit search reads no other unit's state), then
reads the scope's documents in the core instead of starting a data program per unit: it
reuses the scope's namespace listing (asking one empty prefix listing for `--unit`), derives
each unit's artifact keys in listing order, checks every scope unit's state before any
document read, and asks one batched `store.get` group for all artifact keys. A missing named
unit refuses `ERR_ENTITY_NOT_FOUND` before the group, a failed group refuses under
`search.query`'s read line with the storage code and line, and the merged rows map onto the
shared row shape in the binary (the container derived in the module: `<unit>/backlog`,
`<unit>/knowledge`, or `<unit>/journal`, a lane row's the address form
`<unit>/lane/<lane>/<recipe|journal|report>`; the address, the read, and the closed label),
applying the limit once. `ctx unit search` starts no program for a unit.

## The tests

The vitest project `unit-record` (`tests/unit-record`, `bun run test:unit-record` from
`tests/`) proves the record logic once, on posix: the record compliance cases through this
data program over a staged store, the module's own cases (the canonical refs and the write
refusal, the file-pointer exemption, the legacy ref, the active listing, the per-unit
read), the audit classes, and the render views (`render-views`); the exact search rule is
pinned by the core tests (`base/crates/ctx-core/tests/search.rs`). The vitest project
`unit-verbs` (`tests/unit-verbs`, `bun run test:unit-verbs`; `bun run test:unit` runs both
unit projects) proves the `ctx unit` and `ctx lane` verbs once, on posix: one file per verb
family, each over its own seeded snapshot built through the verbs, the REF, UTF-8, NUL,
newline, and carriage return matrices over every write path (the binary's verbs, each
answer byte compared), `reads-native` and `writes-native` running every verb of the module in
a drawer holding no script under failing sh and awk shims with an empty log, the record an
old consolidation fold left read from planted static bytes, and the fault cases (a
read-only store, an interrupted waiter, a killed writer, a held lock, concurrent writers,
and an encoder whose `od` fails or reads short under a write and under the pointer rewrite).
The record crate's own tests (`cargo test` from `base/`) hold the parity of its functions
and its views; the frozen v0.86.0 scripts were the differential's other side in the lanes'
scratch, and a write verb's answer is now pinned by both. The store fuzzer's
unit-shaped profile (`tests/drivers/store-fuzz.test.ts`) is the seeded differential proof of the
store calls the module makes across posix and the test suite's fixture driver.
