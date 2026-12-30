# unit: off-path module map

Low-level maintainer notes for the core-shipped unit module. Main workflow surfaces teach the record through `ctx unit`; nothing here is linked from boot, laws, `ctx help`, or the top README.

## Module contract

`module` carries the discovery line and the package description:

```text
# summary: the unit module: a unit's records (scopes, plans, notes, waits, findings, entries, lanes) and the commands over them
```

The engine discovers `.contexture/modules/unit/`, reads the summary for `ctx help`, and takes the verb table from the binary, which carries every verb's help block and answers the record commands in process. The module folder is:

```text
module        the summary, the version, and the description the compose reads
laws          the module's law fragment, the rules the compose merges into the generated layer
data          the storage declaration for the unit namespace
scripts/data  the native data program the build places here (private), never a verb
README.md     this map
```

## Record containers

The unit module owns eight record containers plus the rhythm module's own container `rhythm`. Each container has one declaration record in the module's reserved declaration area (`_decl`), seeded by `ctx init` for a fresh workspace and landed by `ctx migrate` for an existing one; the declarations are built by the pure core (`ctx-core`'s `unit_records::declarations`) and carry the container's fields, moves, and removal rule. Every unit container declares `remove: "never"`: nothing in a unit is removed, a note or wait is let go, a finding is withdrawn, a scope is dropped, a unit is closed.

| container | parent | address form | notes |
| --- | --- | --- | --- |
| `unit` | none | `<unit>` | status `active` or `closed`; objective, outcome, repos, reference units, `rhythm_stamp` |
| `scope` | `unit` | `<unit>/scope/<name>` | status `waiting`, `in_hand`, `concluded`, or `dropped`; objective, criteria, plan, part_of |
| `note` | `unit` | `<unit>/note/<id>` | minted id (`n1`, `n2`); text never changes; about no scope or named scopes |
| `wait` | `unit` | `<unit>/wait/<id>` | minted id (`w1`, `w2`); on whom, for what, about; arrived or let go |
| `finding` | `unit` | `<unit>/finding/<NAME>` | settled truth; settle, replace, withdraw; references and digests |
| `entry` | `unit` | `<unit>/entry/<slug>` | old entries shown apart, never rewritten; let go or digested |
| `lane` | `unit` | `<unit>/lane/<name>` | one record: brief, report, handed_from; no status |
| `journal` | `lane` | `<unit>/lane/<name>/journal/<slug>` | a lane's journal entries; new entries and migrated old entries |

The container words are the ruled ones: `entry` is a unit's old entry and `journal` is a lane's journal; new entries and migrated old entries sit at the same real addresses. Every record carries the mechanical fields (`_born`, `_changed`, `_change`, `_version`), and a change in place leaves one trace record in the reserved trace area (`_trace`), holding the stored bytes as they stood. The reserved areas are admitted only on the shared record path and hidden from lists, scans, searches, the leftovers probe, and search rows.

The unit's rhythm stamp is the `rhythm_stamp` field, set by the `--rhythm` flag on any act that writes into the unit and on `ctx unit lane delegate`, checked against the rhythm copy in effect, and read by `ctx rhythm current`.

## Layout and code

The record model and every command's decision live in the pure core crate (`ctx-core`), split by family:

- `unit_records`: the decisions and answers for unit, scope, plan, note, wait, finding, lane, load, stamp, update, reads, rhythm records, declarations, and the conversion of old unit records.
- `record_write`: the shared record logic, the private record door's wire, the pure write plan, granular forms, references, trace, mechanical fields, declaration records, and the renaming rule.
- `store_text`, `store_rule`, and `store_decl`: the stored record grammar, the declaration grammar and rules, the key rules, and the shared checks.
- `units`, `entries`, `findings`, `lanes`, `load`, `rhythm_records`, `search`, and `sweep`: the shared reads and the sweep plan.

The shared loop (`ctx-loop`) fetches, takes the unit turn under its lock, builds the conditional batch, and lands the plan whole; ctx verbs tell hooks through the engine hook runner in process (`engine/src/hooks.rs`). The record crate keeps the data program's doors and the renderer of refusals. The engine crate's `unit_verbs` holds one module per verb family and the quiet alias modules; the text views live in `engine`'s `views` and `record`'s wire renderers. The storage layer is the configured driver; the module never names it.

Every write is a whole-record change through the shared record path: the pure plan checks the declaration's fields, moves, and removal rule, the references, the version condition, and the mechanical fields, builds the trace, and lands one conditional batch all or none; a refusal leaves nothing written. A write leaving the bytes equal answers unchanged with no trace.

## Storage and declaration

`data` declares the unit namespace: root `.contexture/units`, fallback root `.contexture/sessions` (the root releases before the move wrote), suffix `.md`, and key `<unit...>`. The storage layer reads the root first, then the fallback; a unit moves from the fallback to the root at its next landing write, and a unit held in both roots refuses the write naming the collision. The leftovers probe and sweep know the reserved areas and never count a declaration or trace as a leftover.

`ctx unit list` runs the leftovers nudge on its first listing of the day: it measures every leftover the record's storage holds beyond its records, the storage layer's read-only probe kinds and records of no declared container, the same items and count `ctx unit diagnose --leftovers` and `ctx unit migrate --sweep`'s dry run name, and prints one line naming the dry run `ctx unit migrate --sweep --dry-run --all` and the human's word before any sweep. `ctx unit migrate --sweep` is the sweep verb, one segment per unit (or `--all`), moving leftovers into a backup or deleting them, never touching records or declarations, counting a unit named twice once, counting a folder emptied only when removal empties it, and naming a link at a key path while stopping only that unit's sweep under `--all`; `ctx migrate` is the whole workspace migration to format 2.

The old unit migration (the format-1 documents to records, the old rhythm files to rhythm records, the old stamps to each unit's `rhythm_stamp`, and the declarations born at migration) runs through `ctx migrate`; the conversion is pure in `ctx-core`'s `unit_records::convert`. A migrated record carries only what is known: an unknown time is omitted from stored bytes, `_change` is `not_said`, and `_version` is 1.

## Hooks

The unit commands fire the ruled hook points through the engine's hook runner (`engine/src/hooks.rs`): `scope-in-hand` (on a scope begun in hand, turned to, or turned in hand by ctx itself), `scope-concluded`, `scope-dropped`, `scope-reopened`, `close`, `load-pre`, `load-post`, and `load-end` (after the last load page). A lane report landing and a `--rhythm` stamp fire no hook. The manifest parser refuses the retired point names. A point hook runs in discovery order; a failing hook warns unless it declares itself blocking.

## Load and reads

`ctx unit load <unit> [<page>] [--lane=<lane>] [--json]` renders the unit's records in the pinned section order: the unit's objective and status, next, what arrived from outside, the referenced units' lines, scopes in hand in full, waiting scopes one line each, open waits, notes about no scope, findings whole, concluded and dropped scopes one line each, old entries apart with a footer, and the rhythm line labeled `rhythm:`. A page ends at the line or byte budget, never mid-body; `load-end` fires after the last page. `--lane` answers a lane's load: its brief, the scope it was handed from, and the unit's findings, with no journal entries. The refs form streams named units read-only and fires no load hooks.

`ctx unit get`, `ctx unit history`, `ctx unit refers`, `ctx unit events`, `ctx unit search`, and `ctx unit check` read the record: get reads one or more addresses across owners and answers removed things with why and at; history reads the traces of a thing in place; refers reads what refers to an address; events reconstructs a unit's events in time order; search labels what no longer stands and never finds a removed thing; check tests the unit's records against their declarations.

## Quiet aliases

Today's unit verbs stay as quiet aliases over the new commands: `task` over the scope commands; `bootstrap` over `begin` (carrying the old repos argument at birth); `objective` and `refs` over `unit update` parts; `entry` over `get` and `load`; `record` over `note add`; `finding add`, `show`, `supersede`, and `drop` over `settle`, `get`, `replace`, and `withdraw`; `refs-to` over `refers`; and `close` and `reopen` as the same words. Facts a new act requires that the old verb never took are recorded as not said, never invented. Multi-act alias calls land as one write, all or nothing, with no `+` join; the one joined form is `ctx unit wait arrived ... + finding settle ...`. The retired verbs `audit`, `refresh`, and `stamp` answer rc 0 with one line naming the new act, and `transfer` refuses naming the acts that replace it.

## Tests

The `unit-verbs` vitest project proves the `ctx unit` and `ctx lane` verbs end to end over staged workspaces, one file per family plus the aliases, load, rhythm, reads, and fault cases; the `engine` project holds the help and builtin table cases; the Rust tests in `ctx-core`, `ctx-record`, `ctx-loop`, and `ctx-storage` prove the record rules, declarations, trace and landing, and the shared checks directly, each with planted breaks.
