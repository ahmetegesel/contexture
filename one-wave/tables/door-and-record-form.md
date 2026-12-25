# one wave, step two, table three: the private door wire and a record stored form

Written at A3 (2026-12-25) by lane table-door-and-record-form of unit one-wave-records-and-commands from the master detail `store#detail/unified-ecosystem--build-the-record-as-pieces--20` (version 20), the draft of the verbs `store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23`, the findings and ground reports the recipe names, and the code on main at `8dc45b2c` read whole at the root checkout. Field names shared with table `unit-containers.md` (`_born`, `_changed`, `_change`, `_version`, and the trace's own field names) were aligned to that table when this table was written; where the two tables differed at writing (the stored form, the trace fingerprint's spelling, the trace scope's value, the caller pair, the removal record's fields, the declaration field order, and the third rule's spelling), the master's check and the cross-pass settled them as recorded in the open questions, and the sibling table must match this one.

How to read this table: every row carries one example and cites either the ruling behind it or a named choice. A named choice has no ruling; it is asked as a question for the master in the last section, with the dispatcher's provisional answer, and the work goes on with the provisional answer until the master answers. Addresses like `alpha/scope/ship-the-door` are examples (`alpha` is an example unit). The stored texts in code blocks are exact bytes in the record grammar, and the sha256 values shown were computed over those exact bytes. Table `unit-containers.md` renders records JSON-like (numbers, booleans, and null native); that rendering is a view: the stored form is this table's record grammar, every line value quoted (master's check, THE STORED FORM). The two tables agree on the shared mechanical names (`_born`, `_changed`, `_change`, `_version`) and the trace's own field names. The master's check and the cross-pass decided the remaining differences for this table: references are the built-in `ref` lines, the trace fingerprint is bare 64 lowercase hex, the trace scope is the full record name, the caller is one line field `kind:id` omitted when unsaid, the removal record's fields are `removed`, `why`, and `at`, the declaration field order is `module`, `parent`, `name`, the third rule is `remove: "never"`, and a note's standing is `in_front`. The sibling table must match these, and the cross-table pass carries them.

## 1. THE PRIVATE DOOR WIRE

### 1.1 the operation and the request list

Ruling: detail part 4, entry `2026-12-19-ruling-the-private-door-takes-record-writes-and-no-bundle`: the private door takes record writes and no bundle; a write through it is a list, each item a record with its container, address, and fields, or a removal with its reason, any item conditional on the record still being at a given version; the shared logic fills times and versions, checks each record against its declaration, keeps the traces, and builds the driver batch itself; no extension sees storage's raw format again. The call name, the header spelling, and the answer shape are named choices (open question: the wire's spelling).

| row | shape | example | ruling or named choice |
|---|---|---|---|
| operation | `ctx _data record-write`, the whole request on stdin, run by a module's own program with `CTX_MODULE` and `CTX_MODULE_DIR` set by ctx as today; the caller's own module namespace is the one its data file declares | `ctx _data record-write < request.txt` | named choice |
| request | a list of one or more items in order, landing as one batch all or nothing; blank lines skipped; an item opens at column 0 with `item=record` or `item=remove` | the request in 1.5 | detail part 4 ruling; list order is a named choice |
| item headers | `container=`, `address=`, `if-version=`, and optional `how=`, `why=`, `part=`, `unit=`, `scope=` for a record; `reason=` for a removal; one line each, at most once per item, the value in the payload escape of the record text (`\\`, `\n`, `\t`, `\r`) | `container=unit/scope`; `address=alpha/scope/begin-the-work`; `if-version=1` | detail part 4 ruling for the pieces; spelling named choice |
| item fields | for `item=record`, the record's declared fields and its `ref` lines in the stored record grammar of 2.1 (`name: "value"`, a list field one line per item, a block field `name ::` with a two-space-indented body); never a mechanical field and no lane field (a child's place is its address under its lane) | `objective: "Ship the record wire and its stored form"` | detail part 4 (a record with its fields); grammar from `base/crates/ctx-core/src/store_text/record.rs`; named choice |
| write item | creates the record when none stands at the address, or changes the record in place when one stands; the address is the record name, its address without the module | `item=record`, `address=alpha/scope/begin-the-work` | detail part 4; part 6 entry `2026-12-19-ruling-the-shape-of-record-names` (a record's name is its address without the module, `<unit>`, `<unit>/<container>/<id>`, deeper the same) |
| lane-parent container | the containers `note`, `wait`, `finding`, and `scope` are declared a second time with the lane as their parent, so a child writes inside its lane with `container=unit/lane/<container>` and address `<unit>/lane/<lane>/<container>/<id>`, names unique for each parent; no lane field stands on any record | `container=unit/lane/note`; `address=alpha/lane/l1/note/n1` resolves `_decl/unit/lane/note` | master's check point two; detail part 5 piece one (identified by module, parent, and name; names unique per parent); HOW_PIECES_AS_RECORDS_ARE_BUILT point 11 (nesting carried by the address) |
| removal item | removes the record at the address with its non-empty reason; `reason=` is required and carries it | `item=remove`, `reason=the note was let go` | detail part 4 (a removal with its reason); entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4 |
| old write ops retired | `record-put`, `record-set`, `record-check`, `put`, `delete`, and `batch` retire as write entry points: `record-write` carries record writes, `put` and `delete` are raw writes that bypass declarations, mechanical fields, and traces, and `batch` (the bundle) is gone because the shared logic builds the driver batch itself; the remaining reads are `get`, `list`, `scan`, `search`, `root`, and `record-get` (1.7) | `ctx _data batch`, `ctx _data put`, and `ctx _data delete` are no longer served | detail part 4 ruling (takes record writes and no bundle; no extension sees storage's raw format again); `base/crates/engine/src/data.rs` serves `put` and `delete` today (`base/crates/engine/src/data/ops.rs#put`, `#delete`); the exact read set is a named choice |
| granular forms not carried (limit) | the door carries whole records and no granular form: a labelled part, an exact stretch, or text added at the end is never a door item; a module that edits part of a stored value writes the whole changed record, so the docs extension keeps its own edit engine; accepted as a limit for this wave | a docs edit of one stretch writes the whole changed record through `record-write` | master's check, THE DOOR; CORRECTIONS_AS_SETTLED verdicts 12 and 13; accepted as a limit for this wave |

### 1.2 what the shared logic fills, checks, traces, and builds

| step | what it does | example | ruling or named choice |
|---|---|---|---|
| fills times and versions | at birth: `_born` and `_changed` take the clock reading, `_change` is `not_said`, `_version` is `1`; at a change in place: `_born` is kept, `_changed` takes the clock reading, `_change` takes the item's `how` or `not_said`, `_version` is the old version plus one | `alpha/scope/ship-the-door` is born at `_version: "1"`; `alpha/scope/begin-the-work` moves from `"1"` to `"2"` | detail part 3, entry `2026-12-19-ruling-a-birth-time-a-change-time-and-a-version-on-every-record`; names opening with an underscore, A35 H default (entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`) |
| fills field defaults | a creating write fills a declared field's default, `default: today` from the date handed to the door, as today's record writes do | `dumped: "2026-12-20"` filled at birth from `default: today` | CORRECTIONS_AS_SETTLED verdict 17; `base/crates/ctx-core/src/store_text/fields.rs#apply` |
| fills the driver condition | builds `if-match=` from its own read: `absent` for a create, the sha256 hex of the stored record's bytes for a change in place or a removal; the caller's `if-version` stays in the core and never reaches the driver | `if-match=c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b` on the update item of 1.5 | CODE report HOLDS 2 (the core checks the version, the driver checks the bytes), lane `ground-the-one-wave-against-the-code-on-main`; detail part 4 ruling |
| checks item kind and shape | `item=record` or `item=remove`; container, address, and (for a record) fields present; (for a removal) reason non-empty; no header before an item or twice in one item; no mechanical field among the fields | `item=patch` refuses in 1.8 | detail part 4 (each item a record or a removal); lines are a named choice |
| checks the container | resolves the container's declaration record in the module's reserved declaration area (a top-level container `_decl/<name>`, a child `_decl/<parent-path>/<name>`; a lane-parent `note`, `wait`, `finding`, or `scope` sits at `_decl/unit/lane/<container>`); refuses an undeclared container (no declaration record stands; this wave has no declaration-dropping state, a declaration is never removed) | `container=unit/scope` resolves `_decl/unit/scope`; `container=unit/lane/note` resolves `_decl/unit/lane/note`; an undeclared container refuses in 1.8 | detail part 5 piece three, entries `2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage` and `2026-12-19-ruling-undeclared-data-refused-and-the-migration-names-modules-that-declare-nothing` |
| checks the record against its declaration | declared fields only, required present, line or block shape, list rules, one-of values, no leftover field, no CR, valid UTF-8, a line value on one line, no NUL in a block, as today's field validator checks | `status: "PENDING"` refuses against `one-of OPEN|PICKED|DROPPED` | detail part 5 piece one; CORRECTIONS_AS_SETTLED verdict 16; `base/crates/ctx-core/src/store_text/fields.rs#apply`; detail part 4 ruling |
| checks the field change rules | a field line marked `never` may not change; a field named in the moves is a status and changes only along a listed move, with the fields and correction facts that move needs present; an unmarked field changes in place with a trace | changing an idea's `dumped` refuses; `drop` needs `reason`; `reopen` needs `how` and `why` | CORRECTIONS_AS_SETTLED verdicts 15 and 17; entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`; detail part 5 piece two |
| checks a kind never removed | a container whose declaration says `remove: "never"` refuses a removal item | removing an `idea` refuses | CORRECTIONS_AS_SETTLED verdict 17; detail part 5 piece two; master's check, THE THIRD RULE OF A DECLARATION (the table reads it rightly; the kinds list of `unit-containers.md` is a misreading) |
| checks the condition on version | `if-version=absent` requires no record at the address; `if-version=<N>` requires the record standing at version N; a removal refuses `absent` | the update item with `if-version=1` against a record at version 2 refuses in 1.8 | detail part 4 ruling (any item conditional on the record still being at a given version); part 3 (the version takes the fingerprint's place as the condition) |
| checks the name reuse | when no record stands at the address, reads the fixed removal record once; a create at a removed name refuses naming the removal and its reason | `_trace/alpha/note/n1/removed` holds `why: "the note was let go"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4; A35 G default (one fixed name, one read) |
| checks references | every `ref` line and every reference value the write adds or changes is shape-checked and its target walked through the owner's get in the core's own decision; a short form, a broken shape, an owner with no get verb, an owner not installed, and a target that does not exist each refuse in 1.8 | `ref: "unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT"` is walked and found | master check note one, finding `unit#one-wave-records-and-commands/finding/WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE`; today's check and its classes (`base/crates/ctx-core/src/tasks.rs#refs_check`, `#addresses_seen`); whether unchanged refs on an update are re-walked is an open question |
| traces | every change in place whose content differs from the old record's leaves exactly one trace; a write whose content equals the old record's leaves none (equality defined in 2.2); a birth leaves none; a removal leaves its version-named trace and the fixed removal record; one pure core function builds the trace and the shared logic lands it in the same batch | traces in 3.4 | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` points 2, 4, 5, 6; detail part 4 ruling; content equality defined in 2.2 |
| builds the driver batch itself | one batch for the whole request in request order, each item's data action then its trace actions; every action carries `action=put` or `action=delete`, `key=`, and `if-match=` (`value_b64=` on a put); trace puts and the removed record put carry `if-match=absent`; no caller wire and no nested batch | the six actions of 1.6 | detail part 4 ruling; entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 6; CODE report HOLDS 3; `base/crates/ctx-loop/src/land.rs#encode` |

### 1.3 conditions on versions

| condition | meaning | example header | ruling or named choice |
|---|---|---|---|
| `if-version=absent` | create only: the address must hold no record; a standing record refuses | `if-version=absent` on the create of `alpha/scope/ship-the-door` | detail part 4; the word `absent` and the create meaning are named choices |
| `if-version=<N>` | the record must stand at version N; another version refuses; a missing record refuses | `if-version=1` on the update of `alpha/scope/begin-the-work` | detail part 3 and part 4 ruling |
| omitted | applies to the record as it stands when the shared logic reads it: create if absent, change if present, remove if present; the shared logic still conditions the driver action on the bytes it read, so a concurrent change refuses the whole batch | `item=remove` with no `if-version` removes what stands | named choice; the write still cannot silently overwrite because its `if-match` is the sha256 of the bytes read |
| malformed | empty, non-numeric, zero, negative, or `absent` on a removal refuses | `if-version=two` | named choice |
| where checked | the core checks the version against the stored record's `_version`; the driver checks the bytes it read through `if-match` under its namespace lock; the caller never sees a fingerprint | `if-match=c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b` on the update action of 1.6 | CODE report HOLDS 2; `base/crates/storage/src/posix/batch.rs` checks every condition under the lock before anything lands |

### 1.4 the list form and the answer

The request list order is the landing order and the answer order: records of one command keep the order the command wrote them in (detail part 3). The plan lands whole or not at all; one refusal lands none (detail part 8: all the records a command changes go through the private door as one list of record writes, all or nothing). One clock reading serves the whole request and every record and trace of the request carries it (named choice). The answer is one JSON object line per item, in request order.

| item | answer line | ruling or named choice |
|---|---|---|
| created | `{"key":"alpha/scope/ship-the-door","state":"created","version":1,"fingerprint":"ac709fdf44208470db371c12487057a71e32b0db3d4e3bbde425759a20f4c02a","trace":""}` | answer shape and fields named choice |
| updated | `{"key":"alpha/scope/begin-the-work","state":"updated","version":2,"fingerprint":"1c8b61f03a410257ebb8747ba964f3083b03bb26fdd890a0c3d609fa6dfebe9b","trace":"_trace/alpha/scope/begin-the-work/1"}` | same |
| removed | `{"key":"alpha/note/n1","state":"removed","version":1,"fingerprint":"e2516956be33484b1237ebabbf5bb07c89b3c2016b2da5b7806e207ba173ecd9","trace":"_trace/alpha/note/n1/1"}` | same; the fixed removal record is `_trace/alpha/note/n1/removed` |
| unchanged | `{"key":"alpha/scope/ship-the-door","state":"unchanged","version":1,"fingerprint":"ac709fdf44208470db371c12487057a71e32b0db3d4e3bbde425759a20f4c02a","trace":""}` | same; equal content leaves no trace and keeps the standing bytes (2.2) |

The answer's fields: `key`, the record name; `state`, one of `created`, `updated`, `removed`, `unchanged`; `version`, the record's version after the write (for a removal, the version removed at; for an unchanged write, the standing version); `fingerprint`, the sha256 hex of the record bytes the item leaves (for a removal, the bytes removed; for an unchanged write, the standing bytes); `trace`, the version-named trace key for an update change or a removal, empty for a create and an unchanged write; the fixed removal record of a removal is always `_trace/<record-name>/removed`. A write whose content equals the old record's is the unchanged answer: no write lands, the version stays, no trace is written, and the stored bytes stay exactly as they stood, mechanical fields included (2.2).

### 1.5 the pinned example request and its answer

The request on stdin of `ctx _data record-write`, with `CTX_MODULE=unit` and ctx's `CTX_MODULE_DIR` as ctx sets them:

```
item=record
container=unit/scope
address=alpha/scope/ship-the-door
if-version=absent
objective: "Ship the private door"
criteria: "a list of record writes lands whole or not at all"
status: "in_hand"
ref: "unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT"
item=record
container=unit/scope
address=alpha/scope/begin-the-work
if-version=1
how=changed
why=the aim named the wrong door
part=objective
objective: "Ship the record wire and its stored form"
status: "in_hand"
item=remove
container=unit/note
address=alpha/note/n1
if-version=1
reason=the note was let go
```

The two declarations the example stands on (minimal example containers pinned here only so the pinned request is valid against a declaration; the product's real `unit/scope` and `unit/note` declarations are table `unit-containers.md`'s and step five's, asked in the open question on the declaration's words and move-line grammar, and these scaffold constraints do not amend table 1): `_decl/unit/scope` declares `objective: required line`, `criteria: optional line`, `status: required line one-of waiting|in_hand|concluded|dropped` with no default, and the moves of table 1's `scope` declaration (`begin from none to in_hand|waiting needs objective`, `turn to from waiting to in_hand`, `park from in_hand to waiting`, `conclude from in_hand|waiting to concluded needs outcome`, `drop from waiting|in_hand to dropped needs why`, `reopen from concluded|dropped to in_hand needs how, why`); `_decl/unit/note` declares `text: required block`, `said_by: optional line`, `about: optional lines`, `standing: required line one-of in_front|let_go|put_right|digested`, with no `remove: "never"` line so the removal is allowed. The first item's fields (objective, criteria, status) satisfy the scope declaration; the second item changes `objective` in place (unmarked, so allowed with a trace) and keeps `status: "in_hand"`, so no status move happens, and its old record in lines above carries objective and status, both declared; the `ref:` line is the built-in reference list of 2.1 (composed after the declared fields and never declared by a container, `base/crates/ctx-core/src/store_text/fields.rs#reserved` refusing the name `ref`); the third item removes a note whose old record in 3.4 carries exactly those four declared fields.

The answer on stdout, one line per item in request order:

```
{"key":"alpha/scope/ship-the-door","state":"created","version":1,"fingerprint":"ac709fdf44208470db371c12487057a71e32b0db3d4e3bbde425759a20f4c02a","trace":""}
{"key":"alpha/scope/begin-the-work","state":"updated","version":2,"fingerprint":"1c8b61f03a410257ebb8747ba964f3083b03bb26fdd890a0c3d609fa6dfebe9b","trace":"_trace/alpha/scope/begin-the-work/1"}
{"key":"alpha/note/n1","state":"removed","version":1,"fingerprint":"e2516956be33484b1237ebabbf5bb07c89b3c2016b2da5b7806e207ba173ecd9","trace":"_trace/alpha/note/n1/1"}
```

The old record `alpha/scope/begin-the-work` as it stood before the request (sha256 `c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b`):

```
objective: "Ship the door"
status: "in_hand"
_born: "2026-12-25T09:00:00.000001Z"
_changed: "2026-12-25T09:00:00.000001Z"
_change: "not_said"
_version: "1"
```

The shared logic reads the clock once for the request at `2026-12-25T09:40:03.120544Z`. The created record is the first text in 2.3; the updated record is the second text in 2.3; the removal's old record is the old record in the removal trace in 3.4.

### 1.6 the driver batch the shared logic builds

The shared logic builds one batch wire of today's driver grammar: one action per planned write, in request order, each item's data action then its trace actions. Every action carries `if-match=`: `absent` for a create, a trace put, and the removed record put; the sha256 hex of the stored bytes the shared logic read for an update or a removal. The loop's `land.rs#encode` today accepts only `Put` and `Delete` in a plan of several writes and special-cases a lone `Cond` or `Batch`; with the door's wire gone and the shared logic alone building the batch, the plan carries conditional actions and `encode` emits the `if-match=` line for each action, and the two whole-call special paths can go (CODE report HOLDS 3 and MISSING 10). The batch for the request in 1.5:

```
action=put
key=alpha/scope/ship-the-door
value_b64=b2JqZWN0aXZlOiAiU2hpcCB0aGUgcHJpdmF0ZSBkb29yIgpjcml0ZXJpYTogImEgbGlzdCBvZiByZWNvcmQgd3JpdGVzIGxhbmRzIHdob2xlIG9yIG5vdCBhdCBhbGwiCnN0YXR1czogImluX2hhbmQiCnJlZjogInVuaXQjb25lLXdhdmUtcmVjb3Jkcy1hbmQtY29tbWFuZHMvZmluZGluZy9XSEFUX0lTX0JVSUxUIgpfYm9ybjogIjIwMjYtMTItMjVUMDk6NDA6MDMuMTIwNTQ0WiIKX2NoYW5nZWQ6ICIyMDI2LTEyLTI1VDA5OjQwOjAzLjEyMDU0NFoiCl9jaGFuZ2U6ICJub3Rfc2FpZCIKX3ZlcnNpb246ICIxIgo=
if-match=absent
action=put
key=alpha/scope/begin-the-work
value_b64=b2JqZWN0aXZlOiAiU2hpcCB0aGUgcmVjb3JkIHdpcmUgYW5kIGl0cyBzdG9yZWQgZm9ybSIKc3RhdHVzOiAiaW5faGFuZCIKX2Jvcm46ICIyMDI2LTEyLTI1VDA5OjAwOjAwLjAwMDAwMVoiCl9jaGFuZ2VkOiAiMjAyNi0xMi0yNVQwOTo0MDowMy4xMjA1NDRaIgpfY2hhbmdlOiAiY2hhbmdlZCIKX3ZlcnNpb246ICIyIgo=
if-match=c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b
action=put
key=_trace/alpha/scope/begin-the-work/1
value_b64=cmVjb3JkOiAidW5pdCNhbHBoYS9zY29wZS9iZWdpbi10aGUtd29yayIKdmVyc2lvbjogIjEiCmF0OiAiMjAyNi0xMi0yNVQwOTo0MDowMy4xMjA1NDRaIgpjaGFuZ2U6ICJjaGFuZ2VkIgp3aHk6ICJ0aGUgYWltIG5hbWVkIHRoZSB3cm9uZyBkb29yIgpwYXJ0OiAib2JqZWN0aXZlIgp1bml0OiAiYWxwaGEiCnNjb3BlOiAiYWxwaGEvc2NvcGUvYmVnaW4tdGhlLXdvcmsiCmZpbmdlcnByaW50OiAiYzRiNGNkODYxMWU1YWI5MjdjMmJhMmM3NGUwYWE1MWJiMzBhN2UzOWNlNjU0NTJjZTc2YzdjMDVjZmQ2ODI2YiIKd2hvbGUgOjoKICBvYmplY3RpdmU6ICJTaGlwIHRoZSBkb29yIgogIHN0YXR1czogImluX2hhbmQiCiAgX2Jvcm46ICIyMDI2LTEyLTI1VDA5OjAwOjAwLjAwMDAwMVoiCiAgX2NoYW5nZWQ6ICIyMDI2LTEyLTI1VDA5OjAwOjAwLjAwMDAwMVoiCiAgX2NoYW5nZTogIm5vdF9zYWlkIgogIF92ZXJzaW9uOiAiMSIK
if-match=absent
action=delete
key=alpha/note/n1
if-match=e2516956be33484b1237ebabbf5bb07c89b3c2016b2da5b7806e207ba173ecd9
action=put
key=_trace/alpha/note/n1/1
value_b64=cmVjb3JkOiAidW5pdCNhbHBoYS9ub3RlL24xIgp2ZXJzaW9uOiAiMSIKYXQ6ICIyMDI2LTEyLTI1VDA5OjQwOjAzLjEyMDU0NFoiCmNoYW5nZTogIm5vdF9zYWlkIgp3aHk6ICJ0aGUgbm90ZSB3YXMgbGV0IGdvIgp1bml0OiAiYWxwaGEiCmZpbmdlcnByaW50OiAiZTI1MTY5NTZiZTMzNDg0YjEyMzdlYmFiYmY1YmIwN2M4OWIzYzIwMTZiMmRhNWI3ODA2ZTIwN2JhMTczZWNkOSIKd2hvbGUgOjoKICB0ZXh0OiAidGhlIG9sZCBub3RlIHRleHQiCiAgc2FpZF9ieTogImh1bWFuIgogIGFib3V0OiAidW5pdCNhbHBoYS9zY29wZS9iZWdpbi10aGUtd29yayIKICBzdGFuZGluZzogImluX2Zyb250IgogIF9ib3JuOiAiMjAyNi0xMi0yNVQwODozMDowMC4wMDAwMDBaIgogIF9jaGFuZ2VkOiAiMjAyNi0xMi0yNVQwOTowMDowMC4wMDAwMDFaIgogIF9jaGFuZ2U6ICJub3Rfc2FpZCIKICBfdmVyc2lvbjogIjEiCg==
if-match=absent
action=put
key=_trace/alpha/note/n1/removed
value_b64=cmVtb3ZlZDogInRydWUiCndoeTogInRoZSBub3RlIHdhcyBsZXQgZ28iCmF0OiAiMjAyNi0xMi0yNVQwOTo0MDowMy4xMjA1NDRaIgo=
if-match=absent
```

The driver parses this with today's action grammar (`base/crates/storage/src/posix/batch.rs#parse`): `action=put` or `action=delete`, `key=`, `if-match=`, `value_b64=` on a put. All conditions are checked under the namespace lock before any action lands; one miss refuses the whole batch (today's line, e.g. `store.batch: error: action 2 (put 'alpha/scope/begin-the-work'): key 'alpha/scope/begin-the-work' changed since the read (ERR_CONFLICT)`).

Reserved-area admission: the trace puts here (`_trace/...`) and the shared logic's reads of declarations (`_decl/...`) are keys today's key rule (`base/crates/ctx-core/src/store_rule/key.rs#seg_ok`) refuses for a leading underscore segment, and a module's container pattern (for example `<id>` or `<unit>/<path...>`) refuses them too; the resolver's gate checks the key rule and the pattern on every `store.batch` wire (`base/crates/storage/src/resolver/gate.rs#batch_check`). The one front-door rule: storage's front door admits a key under `_decl/` or `_trace/` ahead of the key rule's underscore refusal and ahead of the module's container pattern only for the shared logic's own record path, its direct reads at the storage front door (`store.get`), its direct writes (`store.put`, `store.delete`), and the batch it builds (`store.batch` puts and deletes); every other call keeps today's checks. A module's own data program is kept out because its plain writes (`put`, `delete`, `batch`, `record-put`, `record-set`, `record-check`, and `fields`) retire (1.1, 1.7), leaving only reads: `list`, `scan`, and `search` hide every underscore segment, and `get` and `record-get` through the data program keep today's key rule and pattern and refuse a reserved key. The shared logic calls the storage library in process and carries the record-path admission; no wire header and no data-program flag asks for it. Named choice, grounded in master G default (admitted at the front door, hidden from every list, scan, and search) and CODE report HOLDS 4 (direct get, put, and delete admit it); asked in the open question on the reserved areas' words and key layout.

### 1.7 the door's read side

The write list is the door's only write. The remaining reads are `get`, `list`, `scan`, `search`, `root`, and `record-get`. `fields` retires with declarations as records (a module reads its declarations from the reserved area). `record-put`, `record-set`, `record-check`, `put`, `delete`, and `batch` retire. `list` keeps today's shape; the front door filters the reserved `_decl` and `_trace` areas out by the key rule, and the shared logic's direct reads and its batch puts admit them under the front-door rule of 1.6.

| row | shape | example | ruling or named choice |
|---|---|---|---|
| list read | `ctx _data list [<prefix>]` answers the driver's listing filtered by the front door's key rule (reserved areas hidden) | `ctx _data list alpha/scope/` answers `{"namespace":"unit","keys":["alpha/scope/begin-the-work","alpha/scope/ship-the-door"]}` | CODE report HOLDS 4 (`base/crates/storage/src/resolver/door.rs#door_list`); the read set and the `fields` retirement are named choices |
| record read | `ctx _data record-get <key> [--json]` answers the stored record bytes, or the removed record's answer when no record stands | `ctx _data record-get alpha/note/n1` answers the removed record naming why `the note was let go` | A35 G default (a get of the missing name answers removed and why by one read); named choice for the line |

### 1.8 refusals

Core-decided refusals render in the one renderer's door form, `record.write: error: <message> (<CODE>)`, rc 1 for a semantic refusal and rc 2 for a storage read or write failure; a storage line travels back byte for byte. The exact wording below is provisional (named choice); the codes reuse today's table (`ERR_INVALID_ARGUMENT`, `ERR_ENTITY_NOT_FOUND`, `ERR_ENTITY_EXISTS`, `ERR_INVALID_TRANSITION`, `ERR_SCHEMA_VIOLATION`, `ERR_STORAGE_READ`, `ERR_STORAGE_WRITE`) plus `ERR_CONFLICT`, the driver's existing word for a condition miss. One refusal lands none of the list.

| refusal | when | example line | exit | ruling or named choice |
|---|---|---|---|---|
| empty request | the request holds no item (empty stdin, or only blank lines) | `record.write: error: a request carries at least one item (ERR_INVALID_ARGUMENT)` | 1 | detail part 4 ruling (a list of record items and removals); list of one or more is a named choice (1.1); wording named choice |
| malformed item kind | the item word is neither `record` nor `remove` | `record.write: error: item 1: unknown item 'patch' (record or remove) (ERR_INVALID_ARGUMENT)` | 1 | detail part 4; named choice |
| missing item piece | a record lacks container, address, or fields; a removal lacks reason | `record.write: error: item 2: a record names its container, address, and fields (ERR_INVALID_ARGUMENT)` | 1 | detail part 4; named choice |
| malformed field line | a field line of a record item fails the record grammar (not `name: "value"` or `name ::`, a bad field name, a missing closing quote, a body line not indented two spaces) | `record.write: error: item 1: malformed record line 2 (ERR_INVALID_ARGUMENT)` | 1 | row 1.1 item fields; `base/crates/ctx-core/src/store_text/record.rs#parse` (`RecordMalformed`); wording named choice |
| stray or duplicate header | a header before any item, or a header twice in one item | `record.write: error: item 1: duplicate line 'if-version=' (ERR_INVALID_ARGUMENT)` | 1 | named choice |
| malformed condition | empty, non-numeric, zero, negative, or `absent` on a removal | `record.write: error: item 1: malformed if-version 'two' (name a version or absent) (ERR_INVALID_ARGUMENT)` | 1 | named choice |
| mechanical field supplied | a write's fields carry `_born`, `_changed`, `_change`, or `_version` | `record.write: error: field '_version' is filled by the shared logic (ERR_INVALID_ARGUMENT)` | 1 | detail part 3 (mechanical, the shared logic writes them); named choice |
| undeclared container | no declaration record stands for the container | `record.write: error: container 'unit/scope' is not declared (ERR_SCHEMA_VIOLATION)` | 1 | detail part 5 piece three; named choice |
| declaration violation | declared fields only, required present, line or block shape, list rules, one-of values, no leftover field, no CR, UTF-8, line one line, no NUL in a block | `record.write: error: field 'colour' is not declared in container 'unit/scope' (ERR_SCHEMA_VIOLATION)` | 1 | CORRECTIONS_AS_SETTLED verdict 16; today's validator kinds and code (`base/crates/ctx-core/src/store_text/fields.rs`, `error.rs`) |
| never-changing field | a field line marked `never` differs from the old record | `record.write: error: field 'dumped' never changes in container 'idea' (ERR_SCHEMA_VIOLATION)` | 1 | CORRECTIONS_AS_SETTLED verdicts 15 and 17; named choice of code |
| status move refused | a status field changes to a value no listed move takes from the old status | `record.write: error: status 'PICKED' changes to 'DROPPED' only along a listed move; container 'idea' lists none (ERR_INVALID_TRANSITION)` | 1 | CORRECTIONS_AS_SETTLED verdicts 15 and 17; entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`; named choice of wording |
| move field missing | a listed move's needed field or correction fact (`how`, `why`) is absent | `record.write: error: move 'drop' needs 'reason' (ERR_INVALID_TRANSITION)` | 1 | same; `how` fills `_change` and `why` goes on the trace (4.3); named choice of wording |
| kind never removed | a removal targets a container whose declaration says `remove: "never"` | `record.write: error: container 'idea' is never removed (ERR_INVALID_TRANSITION)` | 1 | CORRECTIONS_AS_SETTLED verdict 17; named choice of code |
| removal without reason | a removal's `reason=` is absent or empty | `record.write: error: item 3: a removal carries its reason (ERR_INVALID_ARGUMENT)` | 1 | detail part 4; entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4; named choice |
| version condition miss | `if-version=<N>` meets a record at another version | `record.write: error: item 2: 'alpha/scope/begin-the-work' stands at version 2, not 1 (ERR_CONFLICT)` | 1 | detail part 4 ruling; `ERR_CONFLICT` and wording named choice |
| record not found | an update or removal meets no record | `record.write: error: item 2: record 'alpha/scope/begin-the-work' not found (ERR_ENTITY_NOT_FOUND)` | 1 | detail part 4; named choice |
| create over a present record | `if-version=absent` meets a standing record | `record.write: error: item 1: record 'alpha/scope/ship-the-door' already exists at version 2 (ERR_ENTITY_EXISTS)` | 1 | detail part 4; named choice |
| removed name reused | a create at an address whose fixed removal record exists | `record.write: error: item 1: 'alpha/note/n1' was removed: the note was let go; a removed name is never reused (ERR_ENTITY_EXISTS)` | 1 | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4; A35 G default; named choice |
| reference short form | a reference is a retired short form (`journal#`, `knowledge#`, `backlog#`, `lane#`, `task#`, `finding#`, `entry#`, or a `.md#` form) | `record.write: error: malformed ref 'finding#WHAT_IS_BUILT': a reference is a full address <owner>#<path> (ERR_INVALID_ARGUMENT)` | 1 | master check note one; today's sentence and class (`base/crates/ctx-core/src/tasks.rs#refs_check`, `RefShortForm`; `base/crates/record/src/refusal.rs`) |
| reference broken shape | a reference is not one `<owner>#<path>` token without blanks, control characters, or double quotes | `record.write: error: malformed ref 'unit#bad ref': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)` | 1 | master check note one; today's sentence and class (`base/crates/ctx-core/src/tasks.rs#refs_check`, `RefBrokenShape`) |
| reference target missing | a reference the write adds or changes walks to nothing | `record.write: error: ref 'unit#one-wave-records-and-commands/finding/NOT_THERE': target not found (ERR_ENTITY_NOT_FOUND)` | 1 | master check note one; today's sentence and class (`base/crates/ctx-core/src/tasks.rs#addresses_seen`, `RefTargetMissing`; `base/crates/record/src/refusal.rs`) |
| reference owner not installed | a reference names an owner no module carries | `record.write: error: ref 'notes#x/y/z': owner 'notes' is not installed (ERR_ENTITY_NOT_FOUND)` | 1 | master check note one; today's sentence and class (`base/crates/ctx-core/src/tasks.rs#addresses_seen`, `RefOwnerNotInstalled`) |
| reference owner has no get verb | a reference names an installed owner whose module serves no get verb | `record.write: error: ref 'rhythm#work': owner 'rhythm' has no get verb (ERR_ENTITY_NOT_FOUND)` | 1 | master check note one; today's sentence and class (`base/crates/ctx-core/src/tasks.rs#addresses_seen`, `RefOwnerNoGetVerb`); `rhythm` is an installed module with no get verb today (`base/crates/engine/src/listing.rs#ref_owner`) |
| driver batch refused | a race changed the bytes between the shared logic's read and the landing, or the storage refused | `store.batch: error: action 2 (put 'alpha/scope/begin-the-work'): key 'alpha/scope/begin-the-work' changed since the read (ERR_CONFLICT)` | 1 or 2 | detail part 4 (builds the batch; one batch all or nothing); today's storage line travels byte for byte |
| storage read failure | the loop's read failed | the driver's line byte for byte | 2 | today's data door rule (`base/crates/record/src/data_door.rs#verbatim`) |

A write whose content equals the old record's (2.2) is not a refusal: the item answers `state: "unchanged"` with no write, no version bump, no trace, and the standing bytes kept (entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 5). A removed address answers removed and why by the fixed removal record, answered by 1.7.

### 1.9 the host of the check of a batch's conditions shape

| question | what stands today | the master's lean and the choice step four makes | provisional answer and reason |
|---|---|---|---|
| Where does the check of a batch's conditions shape live once the shared logic alone builds the driver's batch? | `base/crates/engine/src/data/cond.rs#wire_conditions` checks the condition lines of a batch wire (`if-match=` under an action, once per action, non-empty) in the engine's data program before the driver for every driver; the resolver's gate (`base/crates/storage/src/resolver/gate.rs#kv_batch` and `#batch_check`) checks keys, patterns, and value caps but not conditions, so a direct caller of the resolver with a conditioned batch passes the condition-shape check by (`base/crates/engine/src/data/ops.rs#batch` is its only caller) | master check note three, finding `unit#one-wave-records-and-commands/finding/WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE`: one home, where the batch is built or at the resolver's gate, chosen in step four and named here | recommended home: the resolver's gate, with the pure check moved from `engine/src/data/cond.rs` into `ctx-core` and called by `resolver/gate.rs` on every `store.batch` wire before any driver. Reason: the rules above the driver apply at storage's front door for every caller (a direct resolver caller and the shared logic alike), the driver stays the wire's one parser, and the engine's batch op disappears with the new door. Step four chooses and records it. |

The door request's own `if-version` condition shape is a different check: it belongs to the shared logic (the core), not to the resolver gate (rows 1.1, 1.2, 1.3).

### 1.10 the private search function with no caller

| question | what stands today | named caller | provisional fate |
|---|---|---|---|
| What becomes of the unit data program's `search.query`? | `search.query` over `base/crates/record/src/search_door.rs#query_call` and `base/crates/ctx-core/src/owner_query.rs#decide_owner_query` and `#answer_owner_query` searches today's documents backlog, knowledge, journal, and each lane's recipe, journal, and report (the state is read only to test the unit's existence and is never searched); it is the unit module's own search kept byte for byte for the low-level door (`base/crates/record/src/lib.rs#main`); nothing outside ctx calls it in this tree; the new commands' search reads records through the core's search over records and the new reads | no caller is named in this table: no new command and no extension in this wave calls the unit data program's `search.query`; the plain door `search` op (`DataOp::Search`, the storage search matched in the core) stays | removed in step four: `base/crates/record/src/search_door.rs`, `base/crates/ctx-core/src/owner_query.rs`, and their owner-query-specific wiring (`Job::OwnerQuery`, `Answer::OwnerQueried`, the `search.query` arm of the record data program, and its tests), unless the master names a caller at the table check, in which case it reads records. `Function::SearchQuery` stays: `base/crates/ctx-core/src/search.rs` uses it for the record search path (`ctx unit search`'s read failures and blank-query refusals), so removing it breaks that path unless search.rs is deliberately rewired to another function (named choice); the removal list does not name it. Rests on master check note four and its lean. |

## 2. THE RECORD AS STORED

### 2.1 the stored record text and its field order

A record is stored in the record grammar of today's store records (`base/crates/ctx-core/src/store_text/record.rs#parse` and `#Record::emit`): a line field as `name: "value"` in the payload escape (`\\`, `\n`, `\t`, `\r`), a list field as one line per item, a block field as `name ::` followed by its body lines each indented two spaces; a record ends with a newline. Stored order is the declaration's field order first, then the built-in `ref` lines, then the four mechanical fields in the order `_born`, `_changed`, `_change`, `_version`. Field names are declared names (lowercase, as today) and the mechanical names opening with an underscore. Today's record grammar refuses an underscore-leading name: `base/crates/ctx-core/src/store_text/record.rs#name_ok` requires an ASCII lowercase first character and `#parse` refuses anything else, so `_born` and the other mechanical names would fail to parse on records and on declaration records alike. The change is in the record grammar's name rule, a named code change of the build and not a design question: `record.rs#name_ok` admits a leading underscore for the mechanical names (`_born`, `_changed`, `_change`, `_version`), while a module's declared field names keep today's rule (`base/crates/ctx-core/src/store_text/fields.rs#name_ok` still requires an ASCII lowercase first character and refuses a leading underscore, and `#reserved` refuses the reserved words including `ref`); a module can mint neither an underscore field nor an underscore key segment.

| row | shape | example | ruling or named choice |
|---|---|---|---|
| declared fields | the container's declared fields in declaration order; optional absent fields are omitted; list fields repeat their line; block fields carry their body | `objective: "Ship the door"`; `what ::` with its body line `  an idea kept until a unit picks it up or the human drops one` | detail part 2 (declared containers with real fields, stored and checked by the shared logic); CORRECTIONS_AS_SETTLED verdict 17; order named choice |
| `ref` lines | the store's built-in reference list, full addresses, composed after the declared fields as today; each is checked by the shared logic | `ref: "unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT"` | `base/crates/ctx-core/src/store_write.rs#compose`; master check note one; cross-pass decision (references stored as built-in `ref` lines); the sibling table must align |
| mechanical fields | filled and raised by the shared logic only, after the declared fields and `ref` lines | `_born`, `_changed`, `_change`, `_version` in 2.2 | detail part 3; A35 H default (names open with an underscore); the exact names and order are named choices |
| stored text against the JSON-like view | the stored bytes are this record grammar; the JSON-like view in table `unit-containers.md` renders the same fields with numbers, booleans, and null native, and renders a list field's items as an array | `_version: "2"` stored here is `_version: 2` in that view | master's check, THE STORED FORM: the stored form is this record grammar and the JSON-like shapes are a view of it |

### 2.2 the mechanical fields every record carries

| field | meaning | values and when written | example | ruling or named choice |
|---|---|---|---|---|
| `_born` | when the record was born | the clock reading in UTC, finer than a second, at the first write; never changes | `_born: "2026-12-25T09:00:00.000001Z"` | detail part 3, entry `2026-12-19-ruling-a-birth-time-a-change-time-and-a-version-on-every-record`; the name and the timestamp spelling are named choices |
| `_changed` | when it last changed in place | the clock reading at birth and at every change in place; a change is any write whose content differs from the old content, judged before the mechanical fields are filled (equality defined below) | `_changed: "2026-12-25T09:40:03.120544Z"` | same; named choice of name and spelling |
| `_change` | how it last changed | `changed`, `wrong`, or `not_said`; `not_said` at birth and when the write gives no `how` | `_change: "changed"` | detail part 3 (`changed, wrong, or not said`); the name `_change` mirrors the detail container's declared `change` and table `unit-containers.md`; named choice |
| `_version` | the record's version | the decimal integer `1` at birth, one more at each change in place; never set by a caller; names the trace with the record's name | `_version: "2"` | detail part 3; A35 H default (the detail container already declares fields named `version` and `change`, so the mechanical ones carry the underscore); the name is a named choice |

The times come from the clock handed in, one reading in universal time finer than a second, never the process id (detail part 3; A35 I default). The pinned spelling in this table is RFC 3339 in UTC with six fractional digits (`YYYY-MM-DDTHH:MM:SS.ffffffZ`); a rule that needs one field's own time declares it as a field of its container, not a mechanical field (detail part 3). A migrated record carries only what is known, never an invented time, its old order kept (detail part 3); in the stored text an unknown time is omitted, and the JSON-like view of table `unit-containers.md` shows it as null (asked in the open question on the mechanical fields' names, spellings, and order).

Equality before the mechanical fill: a write is judged unchanged by comparing its content with the old record's content before any mechanical field is rewritten: the declared fields and `ref` lines it lands against the old record's, plus the write's explicit `how` when it gives one. A write that gives no `how`, or gives the `_change` the old record already holds, leaves the content equal when the declared fields and `ref` lines are equal; a write giving `changed` or `wrong` where the old `_change` differs is a change even when the fields are equal. When the content is equal, the answer is `unchanged` and the stored bytes stay exactly as they stood, mechanical fields included; otherwise the shared logic bumps `_changed`, `_change`, and `_version` and lands one trace holding the old bytes (1.2, 1.4, 3.3).

### 2.3 the pinned example stored records

The record `alpha/scope/ship-the-door` created by the first item of 1.5, exact bytes (sha256 `ac709fdf44208470db371c12487057a71e32b0db3d4e3bbde425759a20f4c02a`):

```
objective: "Ship the private door"
criteria: "a list of record writes lands whole or not at all"
status: "in_hand"
ref: "unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT"
_born: "2026-12-25T09:40:03.120544Z"
_changed: "2026-12-25T09:40:03.120544Z"
_change: "not_said"
_version: "1"
```

The record `alpha/scope/begin-the-work` after the second item of 1.5, exact bytes (sha256 `1c8b61f03a410257ebb8747ba964f3083b03bb26fdd890a0c3d609fa6dfebe9b`):

```
objective: "Ship the record wire and its stored form"
status: "in_hand"
_born: "2026-12-25T09:00:00.000001Z"
_changed: "2026-12-25T09:40:03.120544Z"
_change: "changed"
_version: "2"
```

## 3. THE TRACE

### 3.1 where a trace lives and its name

Ruling: entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points`: the trace lives in one reserved area of every module's namespace, outside everything a load, a listing, or a search reads, admitted at the storage front door for every module and known to the leftovers probe and the sweep as no leftover; it is named by the record's name and the version it replaced, unique by construction, never a time or a process id.

| record in `_trace` | key in the module namespace | example | ruling or named choice |
|---|---|---|---|
| change in place | `_trace/<record-name>/<version-replaced>` | `_trace/alpha/scope/begin-the-work/1` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 2 (record name and version it replaced); the words `_trace`, the slash layout, and the decimal version are named choices |
| removal trace | `_trace/<record-name>/<version-replaced>`, the same trace record holding the whole record as it stood and its reason in `why` | `_trace/alpha/note/n1/1` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` points 2 and 4; named choice |
| removal record | `_trace/<record-name>/removed`, the one fixed name a removed record keeps; fields `removed`, `why`, `at`; a get of the missing name answers removed and why by this one read and a create checks reuse with it | `_trace/alpha/note/n1/removed` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4; A35 G default (one fixed name, one read); cross-pass decision (fields `removed`, `why`, `at`); the word `removed` and the three fields are settled and table `unit-containers.md` must align |
| declaration change | `_trace/<declaration-name>/<version-replaced>`, e.g. `_trace/_decl/unit/scope/1` | `_trace/_decl/idea/1` | detail part 5 piece one, entry `2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage` (declarations traced as records); named choice |

A removal writes both its version-named trace (the change-style trace with the reason in `why`) and the fixed removal record, in the same batch as the delete, so the trace ruling's whole record and fingerprint hold and the fixed name answers at the address. The trace's logic is one pure function of the core that any lander calls, and the shared logic lands the trace with the change in one batch (entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 6; detail part 4 ruling). A declaration's trace carries the reserved declaration name under `_trace/` (`_trace/_decl/...`); the front door admits it under the one reserved-area rule of 1.6 (a key under `_decl/` or `_trace/` admitted for the shared logic's own record path, the trace put in its batch among them), while lists, scans, and searches hide it with the rest of `_trace` (named choice, asked in the open question on the reserved areas' words and key layout).

### 3.2 the trace's fields and the removal record's fields

The trace's fields are declared now as a built-in shape of the core (storage's own kind in the reserved area), stored in the record grammar; an unsaid optional field is omitted from the stored text and reads as empty (named choice; table `unit-containers.md` renders unsaid as null or an empty value). A trace has the fields below in this order: `record`, `version`, `at`, `change`, `why`, `part`, `caller`, `unit`, `scope`, `fingerprint`, `whole`.

| field | holds | example | ruling or named choice |
|---|---|---|---|
| `record` | the traced record's address as `<module>#<record-name>` | `record: "unit#alpha/scope/begin-the-work"` | table `unit-containers.md`'s trace field; entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 2; named choice of spelling |
| `version` | the version it replaced | `version: "1"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 2; table `unit-containers.md`; named choice of line value spelling |
| `at` | when the change or removal happened, the clock reading of the write | `at: "2026-12-25T09:40:03.120544Z"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; table `unit-containers.md`; named choice of name |
| `change` | `changed`, `wrong`, or `not_said` | `change: "changed"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; detail part 3; table `unit-containers.md`; named choice of name |
| `why` | the correction's why; on a removal trace, the removal's reason | `why: "the aim named the wrong door"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; CORRECTIONS_AS_SETTLED verdict 6; table `unit-containers.md` |
| `part` | the part named, when the write names one (a field or a labelled part) | `part: "objective"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; the item header `part=` and the name are named choices |
| `caller` | the caller handed in, as an optional pair of a kind and an id; omitted (not said) in plain ctx, never the process id | `caller: "harness:ses_01"` when a harness hands one; omitted in the examples | A35 I default (entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`: an optional pair of a kind and an id); cross-pass decision: one line field `kind:id`, omitted when unsaid; table `unit-containers.md` must align |
| `unit` | the writing unit when known | `unit: "alpha"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; filled from the item's `unit=` or the core's context, omitted when unknown; named choice |
| `scope` | the scope when known | `scope: "alpha/scope/begin-the-work"` | same; omitted when unknown; cross-pass decision: the full record name (`alpha/scope/begin-the-work`); the sibling table must align |
| `fingerprint` | the sha256 hex (64 lowercase hex characters, no prefix) of the bytes that stood before | `fingerprint: "c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b"` | CORRECTIONS_AS_SETTLED verdict 14; entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; cross-pass decision: bare 64 lowercase hex characters, no prefix; the name is a named choice |
| `whole` | the whole record as it stood, exact stored bytes, as a block field | `whole ::` with the lines of the old record indented two spaces | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 3; CORRECTIONS_AS_SETTLED verdict 3; the block field and its name are aligned to table `unit-containers.md` |

| removal record field | holds | example | ruling or named choice |
|---|---|---|---|
| `removed` | `true` as the line value `"true"` (JSON `true` in table `unit-containers.md`'s view) | `removed: "true"` | A35 G default; table `unit-containers.md`; cross-pass decision (fields `removed`, `why`, `at`); the line value `"true"` is this table's pinned spelling |
| `why` | the reason given on the removal | `why: "the note was let go"` | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4; table `unit-containers.md`; cross-pass decision (fields `removed`, `why`, `at`) |
| `at` | when it was removed | `at: "2026-12-25T09:40:03.120544Z"` | table `unit-containers.md`; cross-pass decision (fields `removed`, `why`, `at`); named choice of name |

The caller is filled by the shared logic from the caller handed in with the job; the wire has no caller header, so an extension cannot claim one (named choice; A35 I and the report's "the trace's caller is not said until an identity exists").

### 3.3 what leaves a trace and what leaves none

| case | trace | ruling |
|---|---|---|
| birth (create) | none; nothing stood before | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 5's rule (a trace holds what stood; nothing stood at birth); detail part 3 |
| change in place with new bytes different from the old | exactly one trace at `_trace/<record-name>/<version-replaced>`, holding the whole record as it stood, the fingerprint, the time, the part named, change and why, the caller, the unit and scope when known | entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` points 2, 3, 6 |
| write whose content equals the old record's (2.2) | none; the answer says unchanged and the stored bytes stay as they stood | point 5 |
| removal | one trace at `_trace/<record-name>/<version-replaced>` (with the reason in `why`) and one fixed removal record at `_trace/<record-name>/removed` (`removed`, `why`, `at`), in the same batch as the delete | points 3 and 4; A35 G default |
| declaration changed through the shared logic | one trace at `_trace/<declaration-name>/<version-replaced>` | detail part 5 piece one (declarations traced as records); a declaration written by the installer is untraced in this wave (A35 H) |
| migration rewrite under the freeze | none; the migration rewrites with the backup holding what stood | detail part 5 piece two, entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked` |

### 3.4 the pinned example traces and removal record

The change trace `_trace/alpha/scope/begin-the-work/1` written by the second item of 1.5, exact bytes:

```
record: "unit#alpha/scope/begin-the-work"
version: "1"
at: "2026-12-25T09:40:03.120544Z"
change: "changed"
why: "the aim named the wrong door"
part: "objective"
unit: "alpha"
scope: "alpha/scope/begin-the-work"
fingerprint: "c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b"
whole ::
  objective: "Ship the door"
  status: "in_hand"
  _born: "2026-12-25T09:00:00.000001Z"
  _changed: "2026-12-25T09:00:00.000001Z"
  _change: "not_said"
  _version: "1"
```

The removal trace `_trace/alpha/note/n1/1` written by the third item of 1.5, exact bytes:

```
record: "unit#alpha/note/n1"
version: "1"
at: "2026-12-25T09:40:03.120544Z"
change: "not_said"
why: "the note was let go"
unit: "alpha"
fingerprint: "e2516956be33484b1237ebabbf5bb07c89b3c2016b2da5b7806e207ba173ecd9"
whole ::
  text: "the old note text"
  said_by: "human"
  about: "unit#alpha/scope/begin-the-work"
  standing: "in_front"
  _born: "2026-12-25T08:30:00.000000Z"
  _changed: "2026-12-25T09:00:00.000001Z"
  _change: "not_said"
  _version: "1"
```

The fixed removal record `_trace/alpha/note/n1/removed` written by the third item of 1.5, exact bytes:

```
removed: "true"
why: "the note was let go"
at: "2026-12-25T09:40:03.120544Z"
```

A trace's `whole` block keeps nested block fields by indenting every old line two more spaces, so the old record's bytes are recovered exactly (an old `text ::` body line becomes four spaces under a nested `whole ::`). The caller is omitted in these examples because plain ctx says nothing (not said).

## 4. THE DECLARATION RECORDS

### 4.1 where a declaration lives and its identity

Ruling: detail part 5 piece one, entry `2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage`: every container of every module is a declaration record, its name, what it sits inside, its minting, its fields, and the rules on how its fields change, kept in a reserved area of its module's own namespace and identified by module, parent, and name, names unique per parent; a module ships its declarations and its install writes them; ctx's own modules' declarations come with ctx and are written by init and by the migration before any of their data; declarations are records like any, read by one command, checked before a change breaks data, and traced when changed.

| row | shape | example | ruling or named choice |
|---|---|---|---|
| reserved area | `_decl` at the top of every module namespace (beside `_trace`); no module can mint a leading underscore segment | keys under `_decl/` in the ideas namespace | detail part 5 piece one; A35 G default; the word `_decl` is a named choice |
| declaration key | `_decl/<name>` for a top-level container; `_decl/<parent-path>/<name>` for a child, where `<parent-path>` is the parent container's path from the module root, e.g. `unit` or `unit/lane` | `_decl/idea`; `_decl/unit/scope`; `_decl/unit/lane/journal`; `_decl/unit/lane/note` | detail part 5 piece one (identified by module, parent, and name; names unique per parent); the key layout and container-path spelling are named choices; the lane-parent containers `note`, `wait`, `finding`, and `scope` are declared a second time under `_decl/unit/lane/` (master's check point two) |
| identity fields | `module`, `parent`, and `name` in the record: module the namespace name, parent the parent container path (empty string at top level), name the container's name; names unique per parent in a module | `module: "ideas"`, `parent: ""`, `name: "idea"` | detail part 5 piece one; empty parent spelled `""` is a named choice |
| own kind | declarations are records of storage's built-in declaration kind fixed in the core (they live in storage's own area, which no module declares), checked against the declaration grammar and traced as records when changed through the shared logic | the record in 4.4 | detail part 5 piece one (declarations traced as records); named choice that the declaration kind is built-in, asked in the open question on the declaration's words and move-line grammar |
| store alias | the store module's old declaration addresses `containers/<name>` map to its declaration records as a kept alias | `ctx store get containers/detail` reads the store module's declaration record for `detail` | A35 H default (CODE break 8, RULINGS question 21); entry `2026-12-19-ruling-the-shape-of-record-names` (old addresses answering beside the new) |

### 4.2 the declaration record's fields

Ruling: CORRECTIONS_AS_SETTLED verdict 17 keeps the declaration every container has today, its description, its minting, and one field line for each field in the storage layer's grammar, and adds the three rules of the next section; the words are placeholders until names are settled. The spelling below is the provisional grammar (named choice; open question: the declaration's words and move lines). Declarations are records like any, so they carry the mechanical fields of 2.2 too, after their declared fields; the record grammar's name rule of 2.1 admits the underscore-leading mechanical names on declaration records alike (`base/crates/ctx-core/src/store_text/record.rs#name_ok`), while the field names a declaration's `fields:` lines declare keep today's rule (`base/crates/ctx-core/src/store_text/fields.rs#name_ok`, no leading underscore, and `#reserved` refusing the reserved words).

| field | holds | how it changes | example | ruling or named choice |
|---|---|---|---|---|
| `module` | the module/namespace name | never | `module: "ideas"` | detail part 5 piece one (identified by module, parent, and name); table `unit-containers.md`; named choice |
| `parent` | the parent container path, empty at top level | never | `parent: ""` | same; named choice |
| `name` | the container's name, unique per parent | never | `name: "idea"` | same; named choice |
| `description` | one line describing the container | in place with a trace | `description: "one idea in the dump, kept until a unit picks it up or the human drops it"` | CORRECTIONS_AS_SETTLED verdict 17; today's container declaration (`description`); table `unit-containers.md` |
| `minting` | how a record's id is drawn: `given` or `generated` | never | `minting: "given"` | verdict 17; today's grammar (`minting: "given|generated"`); table `unit-containers.md` |
| `fields` | one line per declared field, a list of lines in today's field grammar (name, required or optional, line or block, list, one-of, default) plus the trailing word `never` for a field that never changes | in place with a trace; ctx's own declaration change is a migrate step | `fields: "dumped: optional line default today never"` | verdict 17; entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`; A35 H default; the words `fields` and `never` and the trailing position are named choices |
| `moves` | one line per status move, a list of lines: the move's name, `from` the statuses it may start from (`none` for a creating move, alternatives joined by `|`), `to` the status it ends in, and `needs` the fields (or correction facts) the move requires | in place with a trace | `moves: "pick from OPEN to PICKED needs picked_by"` | verdict 17; entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`; A35 H default (a moves list names moves and not a face's commands, the later default; a command face maps its verbs onto moves); the words `moves`, `from`, `to`, `needs`, `none`, `|`, and `,` are named choices |
| `remove` | the line saying a thing of this kind is never removed: `remove: "never"`; absent, a record of the container may be removed (traced) | in place with a trace | `remove: "never"` | verdict 17 (one line saying that a thing of this kind is never removed; an idea never removed); detail part 5 piece two; entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 4; the word `never` is settled: master's check, THE THIRD RULE OF A DECLARATION (the kinds list of `unit-containers.md` is a misreading) |

### 4.3 the three rules a declaration states

| rule | how the declaration states it | how the shared logic checks it | example | ruling or named choice |
|---|---|---|---|---|
| a field that never changes | the trailing word `never` on the field's line; a field that says nothing changes in place with a trace | a write changing that field's value refuses | `fields: "dumped: optional line default today never"`; changing `dumped` refuses | CORRECTIONS_AS_SETTLED verdicts 15 and 17; entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked` |
| a status's moves | the `moves` list: each line an act, the statuses it may start from, the one it ends in, the fields it needs; a field named in the moves is a status and changes only along a listed move; creating is a move too (`from none`), listing the create and the status it creates; moves name moves, not commands (A35 H) | a status field change must match a listed move from the old status to the new one, with the move's needed fields and correction facts present; what a move carries that is a correction's fact (`how` and `why`, as reopening's changed or wrong with its why) is checked and split as every change in place is (2.2, 3.2): `how` lands on the record's `_change` (`changed` or `wrong`), and `why` goes on the trace; the part named, caller, unit, and scope go on the trace too | `moves: "pick from OPEN to PICKED needs picked_by"`, `moves: "add from none to OPEN needs what"`, `moves: "reopen from PICKED|DROPPED to OPEN needs how, why"` | CORRECTIONS_AS_SETTLED verdict 17; entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`; detail part 3 for `_change` on the record; A35 H default (moves not commands); the placeholder words and the `how`/`why` need spelling are named choices (open question: where a correction's `how` and `why` are stored) |
| a kind never removed | the line `remove: "never"`; absent, removal is allowed and traced | a removal item on that container refuses, naming the container | `remove: "never"` on `idea`; removing an `idea` refuses | CORRECTIONS_AS_SETTLED verdict 17; detail part 5 piece two; A35 G default; master's check, THE THIRD RULE OF A DECLARATION |

Where the rules are checked: in the shared logic holding the record as it stood and the record as it will be, which every write passes, the private door's record writes included; storage's front door keeps the checks of names and shapes ruled on 2026-12-18 (entry `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`). A declaration written by the installer is untraced in this wave (A35 H default, part 10's untraced installer limit); a builtin declaration changed is a migrate step (A35 H default); the migration rewrites declarations under the freeze with the backup and leaves no traces.

### 4.4 the pinned example declaration record and its record

The declaration record `_decl/idea` of module `ideas`, exact bytes (declarations are records like any, so it carries the mechanical fields too; written in this wave by the migration before its data, the ideas row of the migration's table; ideas is a workspace module with no install hook in its module file, so no install writes it, and ctx's own modules' declarations come by init and migrate per A35 H; the writer of a workspace module's declaration is an open question with the migration as the provisional answer; its birth time is that date's clock reading in this example):

```
module: "ideas"
parent: ""
name: "idea"
description: "one idea in the dump, kept until a unit picks it up or the human drops it"
minting: "given"
fields: "what: required block"
fields: "why: optional block"
fields: "status: optional line one-of OPEN|PICKED|DROPPED default OPEN"
fields: "dumped: optional line default today never"
fields: "picked_by: optional line"
fields: "reason: optional line"
fields: "note: optional block"
moves: "add from none to OPEN needs what"
moves: "pick from OPEN to PICKED needs picked_by"
moves: "drop from OPEN to DROPPED needs reason"
moves: "reopen from PICKED|DROPPED to OPEN needs how, why"
remove: "never"
_born: "2026-12-20T08:00:00.000000Z"
_changed: "2026-12-20T08:00:00.000000Z"
_change: "not_said"
_version: "1"
```

The declaration follows CORRECTIONS_AS_SETTLED verdict 17's own example (pick from OPEN to PICKED needing who picked, drop from OPEN to DROPPED needing a reason, reopen from either back to OPEN, the date `dumped` never changing, an idea never removed); its field lines come from the ideas module's data file at `.contexture/modules/ideas/data`. The declaration's field order is the one its own 4.2 rows list: `module`, `parent`, `name`, then the declared fields and the mechanical fields (the storage's declared order first, then `ref` lines, then `_born`, `_changed`, `_change`, `_version` per 2.1). The container name `idea`, the creating move `add`, and the field-line spelling are provisional (the table unit-containers and the ideas rework settle names, asked in the open question on the declaration's words and move-line grammar).

A record of that container, `2026-12-20-a1b2c` after it was picked, exact bytes (sha256 `ab1f2c747b84cebc3b07516229ff52e8fadb892a57c3c5235a622427d1456c2c`):

```
what ::
  an idea kept until a unit picks it up or the human drops one
status: "PICKED"
dumped: "2026-12-20"
picked_by: "one-wave-records-and-commands"
_born: "2026-12-20T11:02:09.314159Z"
_changed: "2026-12-25T10:05:44.006117Z"
_change: "not_said"
_version: "2"
```

The trace of that change, `_trace/2026-12-20-a1b2c/1`, exact bytes (the old record `2026-12-20-a1b2c` at version 1 had sha256 `c530456e5e3ae91ed3e9885318ec1e114a1ce2771dff475b33ed5a33444c3b51`):

```
record: "ideas#2026-12-20-a1b2c"
version: "1"
at: "2026-12-25T10:05:44.006117Z"
change: "not_said"
part: "status"
fingerprint: "c530456e5e3ae91ed3e9885318ec1e114a1ce2771dff475b33ed5a33444c3b51"
whole ::
  what ::
    an idea kept until a unit picks it up or the human drops one
  status: "OPEN"
  dumped: "2026-12-20"
  _born: "2026-12-20T11:02:09.314159Z"
  _changed: "2026-12-20T11:02:09.314159Z"
  _change: "not_said"
  _version: "1"
```

The ideas module is not a unit module record, so `unit` and `scope` are unknown and omitted; the pick move is not a correction, so `change` is `not_said`; `part` is `status`, the field the move changed.

## 5. ADDRESSES AND RESERVED AREAS

| row | shape | example | ruling or named choice |
|---|---|---|---|
| record name | a record's name is its address without the module: `<unit>`, `<unit>/<container>/<id>`, deeper `<unit>/<container>/<id>/<container2>/<id2>`; a child's record inside its lane has `<unit>/lane/<lane>/<container>/<id>` | `alpha` (the unit's own record); `alpha/scope/begin-the-work`; `alpha/lane/l1/journal/e1`; `alpha/lane/l1/note/n1` (a lane-parent note) | part 6 entry `2026-12-19-ruling-the-shape-of-record-names`; HOW_PIECES_AS_RECORDS_ARE_BUILT point 11 (containers flat, nesting carried by the address); master's check point two (lane-parent containers `note`, `wait`, `finding`, `scope` under the lane, no lane field on any record) |
| module namespace | one namespace per module, its root and key rule in the module's data file as today (placement stays: root, suffix, key pattern); one change of the unit data file's key line is named here, a change of the file and not of the key rule: today's `key: <unit>/<path...>` admits no one-segment key (`base/crates/ctx-core/src/store_rule/key.rs#admits` requires two or more segments for `<unit>/<path...>`), so the unit record `<unit>` fails it; the unit data file's key line becomes `key: <unit...>` beside its existing `suffix: .md` (`base/crates/storage/src/datafile.rs` admits a trailing `<name...>` placeholder when a suffix stands, and key.rs#admits with a multi placeholder then takes one or more segments), admitting the one-segment unit record `<unit>` and every deeper record key | unit namespace `.contexture/units` with `key: <unit...>` and `suffix: .md`, admitting `alpha` and `alpha/scope/begin-the-work`; ideas namespace `.contexture/ideas` with key `<id>` | A35 H default (a module's data file keeps the namespace's placement, root, suffix, and key pattern); detail part 5 piece one; CODE report HOLDS 9; the unit data file's key line change is a named change of the file |
| reserved areas | `_decl` (declarations) and `_trace` (traces) at the top of every module namespace; storage's own areas open with an underscore no module can mint, so there is no clash and no list of forbidden words for them | `_decl/unit/scope`; `_trace/alpha/scope/begin-the-work/1` | part 6 entry `2026-12-19-ruling-the-shape-of-record-names` (storage's own areas open with an underscore no module can mint); `base/crates/ctx-core/src/store_rule/key.rs#seg_ok` refuses a leading underscore segment; the words `_decl` and `_trace` are named choices |
| hidden from reads | the front door hides an underscore segment from every list, scan, and search, so loads, listings, and searches never read declarations or traces; under the one front-door rule of 1.6, the shared logic's direct reads at the storage front door (`store.get`), its direct writes (`store.put`, `store.delete`), and the batch puts it builds admit keys under `_decl/` and `_trace/` ahead of the key rule and the module's container pattern, while a module's data program keeps today's key rule and pattern, has no write op left to ask with, and reads no reserved key | `ctx _data list` answers no `_decl/` or `_trace/` key | CODE report HOLDS 4 (`base/crates/storage/src/resolver/door.rs#door_list`, `#door_scan`, `#door_search`; direct get, put, and delete admit it once the front-door rule does); `base/crates/ctx-core/src/store_rule/key.rs#seg_ok`; `base/crates/storage/src/resolver/gate.rs#batch_check`; entry `2026-12-19-ruling-the-trace-as-put-in-its-seven-points` point 1; named choice, asked in the open question on the reserved areas' words and key layout |
| known to the driver and the sweep | the file driver's walk, sweep, leftovers probe, and health learn the reserved areas as no leftover; the contract takes number 6 in one bump with the health answer of several namespaces | `ctx store check --leftovers` names no `_decl/` or `_trace/` key | A35 G default; detail part 4 and step three; CODE report QUESTIONS 3 |
| name cap for the trace | a record name is capped at 484 bytes (the 512-byte key cap less `_trace/` 7 bytes and the longest version suffix `/18446744073709551615` 21 bytes) and each segment at the 200-byte segment cap, so the record key, its trace key, and its removal key fit; the renaming rule covers a leading dash or underscore, a trailing dot, and a Windows reserved name; the dry run lists every shortened or renamed name | a 484-byte record name still yields a 512-byte trace key at version 18446744073709551615 | A35 G default and BUILDER questions 6 and 12 (CODE breaks 13); the arithmetic and the number 484 are named choices |
| old addresses | old addresses keep answering beside the new; one renaming rule in the core for every workspace, no pointer rewritten anywhere; pointers keep working by applying the rule when asked | an old address naming a record whose name the rule shortened still finds it | part 6 entry `2026-12-19-ruling-one-renaming-rule-for-names-storage-refuses-and-no-pointer-rewritten` |
| rhythm word | the word `rhythm` reserved at the unit module's top by A33 is no longer needed: workspace and extension rhythms stay files, a unit's own rhythm is a record inside the unit | `rhythm/work.md` stays a workspace file; a unit's rhythm is a record inside the unit | A35 C default (entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`) |
| store declaration alias | `containers/<name>` still reads the store module's declaration record as a kept alias | `ctx store get containers/detail` | A35 H default; RULINGS question 21 |

## 6. OPEN QUESTIONS FOR THE MASTER

Each question had no ruling behind it and carried the dispatcher's provisional answer until the master answered; a row the master's check or the cross-pass answered names that answer and its source, and the remaining rows stand on their provisional answer.

| question | provisional answer | why no ruling settles it |
|---|---|---|
| the home of the check of a batch's conditions shape | the resolver's gate, with the pure check moved from `engine/src/data/cond.rs` into `ctx-core` and called by `resolver/gate.rs` on every `store.batch` wire before any driver; step four chooses and records it (the full row is 1.9) | master check note three gives the lean (one home, where the batch is built or at the resolver's gate) and leaves the choice to step four |
| the fate of the private search function `search.query` | no caller is named; removed in step four (`base/crates/record/src/search_door.rs`, `base/crates/ctx-core/src/owner_query.rs`, `Job::OwnerQuery`, `Answer::OwnerQueried`, the `search.query` arm of the record data program, and its tests; `Function::SearchQuery` stays for `base/crates/ctx-core/src/search.rs` unless search.rs is deliberately rewired) unless the master names a caller, in which case it reads records (the full row is 1.10) | master check note four makes removal conditional on step two naming no caller; no ruling forbids the removal |
| the wire's spelling (the operation, headers, item fields, and answer) | `ctx _data record-write`, a line request on stdin (`item=record` or `item=remove`, blank lines skipped, items in request order, headers `container=`, `address=`, `if-version=`, `how=`, `why=`, `part=`, `unit=`, `scope=`, `reason=`, fields in the stored record grammar; a lane-parent container as `container=unit/lane/<container>` with address `<unit>/lane/<lane>/<container>/<id>` and no lane field on any record; whole records only, no granular form), one JSON answer line per item (`key`, `state`, `version`, `fingerprint`, `trace`), refusal lines in the door's `record.write: error: ... (CODE)` form (the rows of 1.8) | detail part 4 settles the design (a list, record items with container, address, and fields, removal with reason, version condition, shared logic filling, checking, tracing, and building the batch) and leaves the wire's own questions to the build; master's check points two and THE DOOR; the ground pass's CODE questions 2 and 6 left the wire's shape open once the driver stays the wire's one parser |
| whether `if-version` may be omitted, and its words | `if-version=absent` is create only; `if-version=<N>` requires version N; omitted applies to the record as the shared logic reads it while the driver condition still guards the read's bytes; a removal refuses `absent`; malformed refuses | the ruling says "any item conditional on the record still being at a given version" (optional), not whether a write may be unconditional nor how absence is named |
| the reserved areas' words and key layout | `_decl` and `_trace` at the top of every module namespace; `_decl/<name>` or `_decl/<parent-path>/<name>`; `_trace/<record-name>/<version-replaced>`; `_trace/<record-name>/removed`; `parent: ""` at top level; container path in headers and parent fields; one front-door admission rule: a key under `_decl/` or `_trace/` is admitted ahead of the key rule's underscore refusal (`store_rule/key.rs#seg_ok`) and the module's container pattern only for the shared logic's own record path (its direct reads, its direct writes, and the batch it builds), while a module's data program keeps today's checks (1.6, section 5) | part 6 settles that storage's own areas open with an underscore and names are unique per parent, not the words, the parent's form (name or path), the slash layout, or how the reserved keys pass the key rule, the container pattern, and the batch gate (`gate.rs#batch_check`); CODE report HOLDS 4 leaves the admission of direct get, put, and delete to the build |
| the removal trace and the fixed removal record | confirmed by the master's check and the cross-pass: a removal writes its version-named trace (`_trace/<record-name>/<version-replaced>`, the whole record, fingerprint, time, the reason in `why`) and the fixed removal record (`_trace/<record-name>/removed`, fields `removed`, `why`, `at`) in the same batch as the delete; the get and reuse check read the fixed name once | master's check, WHAT HOLDS (the trace and the removal record are as ruled); cross-pass decision (removal fields `removed`, `why`, `at`); A33 points 2 and 4; A35 G default; the sibling table must drop its extra `record` field |
| the mechanical fields' names, spellings, and order | `_born`, `_changed`, `_change`, `_version`; UTC RFC 3339 timestamps with six fractional digits; `_change` in `changed`, `wrong`, `not_said`; decimal version starting at `1`; stored after declared fields and `ref` lines in that order; one clock reading per request; a migrated record's unknown time is omitted from the stored text (the sibling table shows null) and is never invented | part 3 names the three facts, the how values, and the version rule; A35 H rules the names open with an underscore and notes the detail container already declares `version` and `change`; the exact names, the date spelling, and the order are not ruled; the rulings say a migrated record carries only what is known, never an invented time, and do not say whether the stored text omits the time or writes a null marker (the sibling uses null); table `unit-containers.md` makes the same provisional choices |
| the stored serialization against table `unit-containers.md`'s JSON-like view | answered by the master's check: the stored form is this table's record grammar, every line value quoted, as pinned in this table; the JSON-like shapes of table `unit-containers.md` are a view over the same fields and values (numbers, booleans, and null native; lists as arrays), and the sibling labels its examples as a view | master's check, THE STORED FORM: the stored form is the record grammar of the table of the door, the JSON-like shapes a view of it; CORRECTIONS verdict 17 keeps the declaration's field grammar |
| the trace's field names and the caller's pair | fields `record`, `version`, `at`, `change`, `why`, `part`, `caller`, `unit`, `scope`, `fingerprint`, `whole` stand as listed; decided by the cross-pass: `fingerprint` as 64 lowercase hex characters with no prefix (the full fingerprint of 3.2), `scope` as the full record name (`alpha/scope/begin-the-work`), `caller` one optional line field `kind:id` (omitted from the stored text when not said), and the removal record's `removed` as the line value `"true"` with `why` and `at`; remaining value spellings stand on this table's provisional answer: `record` as `<module>#<record-name>` (`unit#alpha/scope/begin-the-work`), `version` as a quoted line value (`version: "1"`), `at` as the RFC 3339 time, `change` in `changed`, `wrong`, `not_said`, `unit` as the unit name (`alpha`), `whole` as a block field, unsaid optional fields omitted; the trace's shape built into the core | cross-pass decision (trace spellings: fingerprint bare 64 lowercase hex, trace scope full record name, caller one line field `kind:id` omitted when unsaid, removal fields `removed`, `why`, `at`); A33 point 3 lists what a trace holds and A35 I declares the caller an optional pair of a kind and an id; no ruling fixes the remaining value spellings; the sibling table must align to the decided ones |
| the declaration's words and move-line grammar | fields `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove` in that stored order (2.1's declaration order first, then the mechanical fields); the cross-pass decided the field order `module`, `parent`, `name`; the master's check confirmed `remove: "never"`; field line gets trailing `never`; move line `act from from-statuses to to-status [needs field,...]`, `none` for creating, `|` for status alternatives, `,` for needs; moves name moves not commands (A35 H); declarations are a built-in kind in `_decl`; the two minimal example declarations in 1.5 are this table's example scaffolding only, the product's real `unit/scope` and `unit/note` declarations being table `unit-containers.md`'s and step five's | CORRECTIONS verdict 17 keeps today's declaration and calls the words for the three additions placeholders; cross-pass decision (declaration field order `module`, `parent`, `name`); master's check, THE THIRD RULE OF A DECLARATION (`remove: "never"`); A35 H defaults moves to moves not commands; the move-line grammar, the creating move word, and the declaration kind's own shape remain provisional; table `unit-containers.md` must align its declaration spelling |
| the third rule's spelling: `remove: "never"` against `kinds` | answered by the master's check: `remove: "never"` on the container (one line saying that a thing of this kind is never removed; an idea never removed), absent allowing a traced removal; the `kinds` list of table `unit-containers.md` is a misreading | master's check, THE THIRD RULE OF A DECLARATION: the table of the door reads it rightly; CORRECTIONS verdict 17's sentence and A33's phrase support the one line |
| whether unchanged references are re-walked on an update | walk and check every reference the write adds or changes; do not refuse an update over an old, untouched reference; a new record's every reference is walked | master check note one says every act that writes a reference refuses a reference to nothing in the core's own decision; the rulings do not say whether a record rewritten with its old untouched references re-walks them (old data may carry dangling references) |
| references' stored shape | answered by the cross-pass: references are stored as the built-in `ref` line list of full addresses after the declared fields, checked by the shared logic; table `unit-containers.md` must drop its declared `refs` field | cross-pass decision (references stored as built-in ref lines); declarations today cannot declare a field named `ref` (`store_text/fields.rs#reserved`); master's check holds the stored shape |
| the door's read side and the dry-run form | reads `get`, `list`, `scan`, `search`, `root`, `record-get` keep today's shapes; `fields` retires; `record-put`, `record-set`, `record-check`, `put`, `delete`, and `batch` retire; no dry-run form on the door (the declaration check is the store check command); `record-get` answers the stored record bytes, or the removed record's answer by the fixed removal record when no record stands | detail part 4 settles the write side and says nothing of which read ops stay; plain `put` and `delete` are today's raw writes (`base/crates/engine/src/data.rs`, `base/crates/engine/src/data/ops.rs#put`, `#delete`) and must retire with the rest; CODE question 1 has the docs hook read the old corpus through the door's reads, and no ruling names a `record-check` successor |
| the name cap for the trace key and its arithmetic | record names capped at 484 bytes and segments at 200 bytes so the record, trace, and removal keys fit the 512-byte key cap; dry run lists shortened names | A35 G says the renaming rule caps a name so its trace's key fits, and BUILDER questions 6 and 12 name the length budget and the too-long case; the exact cap is unruled |
| where a correction's `how` and `why` are stored | on the record and in the trace: `how` (`changed` or `wrong`) lands the record's `_change` on every record as part 3 rules (2.2), `why` and the move's other facts go on the trace (3.2), and `how` and `why` are required when a move's needs name them (4.3); a change of content with no `how` takes `not_said` on `_change` and leaves `why` empty on the trace | the A33 rules entry says a correction's facts a move carries go on the trace, not the record, while detail part 3 puts how (`changed`, `wrong`, or `not said`) on every record and the pinned examples in 1.5 and 2.3 land `how=changed` as `_change: "changed"`; the sibling table also keeps `change` on the record and only `why` on the trace; the master may rule the A33 sentence literally (trace only, `_change` dropped for correction moves) |
| the writer of a workspace module's declaration (the ideas declaration's writer) | the migration writes the ideas declaration before its data (the ideas row of the migration's table); ctx's own modules' declarations come by init and migrate (A35 H), a shipped extension's install writes its module's declarations (A33 part 5 piece one), and a workspace module like ideas has no install hook in its module file, so the migration is its named writer in this wave and a fresh workspace's init writes it beside ctx's own declarations unless the master names another writer | A33 part 5 piece one says a module ships its declarations and its install writes them, ctx's own modules' written by init and migrate; A35 H names init and migrate for ctx's own declarations and the installer's untraced limit; neither names the writer for a workspace module with no install hook, and the ideas module file declares commands only |

## 7. SOURCES

- Master detail `store#detail/unified-ecosystem--build-the-record-as-pieces--20` whole: parts 3, 4, 5, 6, 8; entries `2026-12-19-ruling-a-birth-time-a-change-time-and-a-version-on-every-record`, `2026-12-19-ruling-the-private-door-takes-record-writes-and-no-bundle`, `2026-12-19-ruling-the-trace-as-put-in-its-seven-points`, `2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage`, `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`, `2026-12-19-ruling-undeclared-data-refused-and-the-migration-names-modules-that-declare-nothing`, `2026-12-19-ruling-the-shape-of-record-names`, `2026-12-19-ruling-one-renaming-rule-for-names-storage-refuses-and-no-pointer-rewritten`; A35 merged-list defaults G, H, I and the entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`.
- Draft of the verbs `store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23`: THE SET, FOR ANYTHING THAT STATES WHAT IS TRUE NOW, WHAT IS STORED.
- Findings: `HOW_PIECES_AS_RECORDS_ARE_BUILT`, `CORRECTIONS_AS_SETTLED` (verdicts 3, 4, 6, 12, 13, 14, 15, 16, 17, 19), `SEPARATION_OF_CORE_AND_APPS_AS_SETTLED`, `UNIT_VERBS_AS_SETTLED`, `THREE_RUNG_AUTOMATION_LADDER`, `unit#one-wave-records-and-commands/finding/WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE` (notes one, three, four), `unit#one-wave-records-and-commands/finding/WHAT_IS_BUILT`.
- Ground reports: lane `ground-the-one-wave-against-the-code-on-main` (HOLDS 2, 3, 4, 9; QUESTIONS 2, 3, 6), lane `ground-the-one-wave-against-every-settled-ruling`, lane `ground-the-one-wave-against-the-neighbours-and-the-future-plans`.
- The master's check of the five tables: entry `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design` and the cross-pass decisions in entry `unit#one-wave-records-and-commands/entry/2026-12-25-event-1798186008`.
- Code on main at `8dc45b2c`, read whole at the root checkout: `base/crates/record/src/data_door.rs`, `base/crates/engine/src/data.rs`, `base/crates/engine/src/data/cond.rs`, `base/crates/engine/src/data/ops.rs`, `base/crates/engine/src/data/record.rs`, `base/crates/storage/src/resolver/gate.rs`, `base/crates/storage/src/resolver/door.rs`, `base/crates/ctx-loop/src/land.rs`, `base/crates/record/src/search_door.rs`, `base/crates/ctx-core/src/owner_query.rs`, `base/crates/ctx-core/src/data.rs`, `base/crates/ctx-core/src/contract.rs`, `base/crates/ctx-core/src/search.rs`, `base/crates/ctx-core/src/tasks.rs`, `base/crates/engine/src/listing.rs`, and the supporting `base/crates/ctx-core/src/store_write.rs`, `base/crates/ctx-core/src/store_text/record.rs`, `base/crates/ctx-core/src/store_text/fields.rs`, `base/crates/ctx-core/src/store_rule/key.rs`, `base/crates/storage/src/datafile.rs`, `base/crates/storage/src/posix/batch.rs`, `base/crates/record/src/lib.rs`, `base/crates/record/src/refusal.rs`.
- The ideas module's data file `.contexture/modules/ideas/data`, the ideas module file `.contexture/modules/ideas/module`, the unit module's data file `.contexture/modules/unit/data`, the store's declaration `ctx store get containers/detail`, and the detail `store#detail/unified-ecosystem--CORRECTIONS_AS_SETTLED--5` for verdict 17's declaration grammar and example.
- The sibling table `one-wave/tables/unit-containers.md` for the shared field names (`_born`, `_changed`, `_change`, `_version`, trace fields, removal record, `unit/scope` container and status words); where the two tables differ, the difference is named in the opening note, the open questions, and the report.
