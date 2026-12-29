# Docs extension containers: declarations, fields, ways of change, and addresses

Table 5 of step two of unit one-wave-records-and-commands, task
`write-the-five-tables-and-stop-for-the-humans-look`. It lists every container the docs
extension declares, each container's parent, minting, key, and fields with how each field
changes, the docs write path of part 8 and the conversion rules of part 7, the addresses the
docs keep on every surface with the record-name mapping, one stored example record for every
container, and the questions no ruling settles with the dispatcher's provisional answer.

The table sits beside `one-wave/tables/unit-containers.md` (table 1) and follows its
mechanical fields and its named-choice convention. Where a docs ruling and this table differ,
the ruling stands.

## Sources and reading key

- M20: the master detail `store#detail/unified-ecosystem--build-the-record-as-pieces--20`,
  its parts WALKED AT A33, PART 3 SETTLED to PART 10 SETTLED, THE STATEMENT OF THE ONE WAVE'S
  DESIGN, THE MERGED LIST RULED, and THE PLAN OF THE ONE WAVE.
- R-ORDER: the human's ruling of 2026-12-25 that the docs keep no order of their own,
  `unit#unified-ecosystem/entry/2026-12-25-ruling-the-docs-keep-no-order-of-their-own`, carried
  here on the master's word
  `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-docs-keep-no-order-of-their-own-ruled-by-the-human`:
  no skeleton on the doc record, no position on any piece, no `final_newline` field; a doc
  prints its blocks in the grammar's block order and the entries of a block by name; an entry
  with no name gets a generated id; a block has a record of its own only where it holds fields
  of its own. It amends R-DOC's order words; the rest of R-DOC stands.
- A33 entries, each carried in M20:
  - R-DOC: `2026-12-19-ruling-a-doc-is-a-record-with-its-pieces-inside-and-keeps-its-addresses`
  - R-NAME: `2026-12-19-ruling-the-shape-of-record-names`
  - R-RENAME: `2026-12-19-ruling-one-renaming-rule-for-names-storage-refuses-and-no-pointer-rewritten`
  - R-DECL: `2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage`
  - R-RULES: `2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked`
  - R-UNDECL: `2026-12-19-ruling-undeclared-data-refused-and-the-migration-names-modules-that-declare-nothing`
  - R-TIME: `2026-12-19-ruling-a-birth-time-a-change-time-and-a-version-on-every-record`
  - R-DOOR: `2026-12-19-ruling-the-private-door-takes-record-writes-and-no-bundle`
  - R-TRACE: `2026-12-19-ruling-the-trace-as-put-in-its-seven-points`
  - R-MAP: `2026-12-19-ruling-how-todays-data-maps-into-tomorrows-records`
  - R-CONVERT: `2026-12-19-ruling-each-owner-converts-its-own-data-the-docs-by-their-upgrade-hook`
  - R-MIGRATE: `2026-12-19-ruling-migrates-machinery-extended-where-the-migrations-safety-asks`
  - R-WRITE: `2026-12-19-ruling-reads-and-cost-and-the-docs-write-path`
  - R-TEXT: `2026-12-19-ruling-printed-text-that-changes-on-purpose`
- A35RO: the entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`,
  parts A, E, G, H, I, and K, carried in M20 at THE MERGED LIST RULED.
- A40, the human's rulings on the names of 2026-12-25 in the master's word entry
  `unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-names-are-ruled-rhythms-the-acts-that-correct-the-lane-and-two-words`:
  the rhythms ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-rhythms-are-records-the-twin-of-todays-with-two-new-commands`
  (an extension's rhythms are written as records of the rhythm module's container by the installer
  on install and update and removed by its uninstall, untraced in this wave like the declarations
  it writes; the migration turns rhythm files into records; the rhythm module's container sits in
  table 1, not among the docs containers); the correcting-acts ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-each-kind-has-its-own-update-and-nothing-in-a-unit-is-removed-or-looked-at`;
  the lane ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-the-lane-is-the-twin-of-todays-a-brief-a-journal-and-a-report-with-three-commands`;
  and the two-words ruling, entry
  `unit#unified-ecosystem/entry/2026-12-25-ruling-a-unit-is-closed-as-today-and-entry-and-journal-are-the-stored-words-the-names-walked`
  (a unit's ending act is `close`, its status active or closed, and `entry` and `journal` are the
  stored words). Where a ruling and this table or the master's check differ, the ruling stands.
  The docs containers themselves stay at 25, unchanged by A40. Synced on 2026-12-26 to the master's check of steps three to five, the four 2026-12-26 rulings, and step six: every docs container declares `remove: "free"` except `pitfalls` (retired) and carries the optional `original` block field never; conversion passes over failing docs and names each piece with what is off and the post-migration docs command, the dry-run preview and audit name the same; migrated data records omit unknown times from the stored bytes and show null in the view alone, and the literal time is gone; a colliding old entry address resolves by its shown key field with the repo and never answers with another record.
- GRAMMAR: `file#extensions/docs-discipline/.contexture/extensions/modules/docs/scripts/doc.grammar`,
  its prose shapes (sections 1 to 5) and its machine schema (section 6): the 8 kinds, the 8
  header fields, the 23 blocks (21 list blocks, the map block `rule`, the map block
  `member_source`), the 95 block fields, the 11 enums, the keys, first fields, and block orders.
- ENTITY: `file#extensions/docs-discipline/rust/crates/docs-core/src/entity.rs` and its
  contract rule `docs#workspace/docs-module/docs-module-r-98mvk`: the logical addresses, the
  reserved `header` key, the `%XX` encoding, and the entity types.
- DOCSM: the docs module's contract rules in the corpus `docs#workspace/docs-module`:
  - R2: `docs-module-r2` (doc address `<repo>/<slug>`, key rule)
  - R1, R7, R18: `docs-module-r1`, `docs-module-r7`, `docs-module-r18` (write pipeline, audit, conditions, retry, dry run, unchanged)
  - R21: `docs-module-r21` (entry keys, `#N` for a keyless block or legacy entry)
  - R22: `docs-module-r22` (ids, the id draw, ids never change)
  - R23: `docs-module-r23` (new, write, header; kind and repo changes refused)
  - R24: `docs-module-r24` (section, replace, remove)
  - R27, R28: `docs-module-r27`, `docs-module-r28` (read, hash; words that change by R-TEXT)
- DOCSGROUND: the report of lane `ground-pieces-against-the-docs-extension`, A32, its FOUND 2
  to 17, BREAKS 4 to 11, and QUESTIONS 1 to 14 (grounding facts, not rulings).
- CODE: the report of lane `ground-the-one-wave-against-the-code-on-main`, its HOLDS 17 to 24,
  28, 30 and its QUESTIONS 4, 7, 15 (grounding facts, not rulings).
- HOW_PIECES: `unit#unified-ecosystem/finding/HOW_PIECES_AS_RECORDS_ARE_BUILT`.
- CORR: `unit#unified-ecosystem/finding/CORRECTIONS_AS_SETTLED`, verdict numbers in parentheses.
- Table 1: `one-wave/tables/unit-containers.md`, section 1.1 for the mechanical field spellings
  (`_born`, `_changed`, `_change`, `_version`) and its named-choice convention.
- Table 3: `one-wave/tables/door-and-record-form.md`, the private door's wire, a record's stored
  envelope, the trace, the declaration record fields, and the reserved areas. This table pins
  the docs containers' names, keys, field rows, and examples; where a stored envelope or a
  declaration-record field spelling could differ, table 3's spelling stands.
- MASTER: the master's check of the five tables of step two, entry
  `2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design`, the
  dispatcher receipt `2026-12-25-event-1798186008`, and the master's word on the docs' order,
  entry `2026-12-25-the-masters-word-the-docs-keep-no-order-of-their-own-ruled-by-the-human`;
  its answers touching docs stand here where a rule was open or its words changed, and where
  the human's ruling of 2026-12-25 takes their place the ruling is cited as R-ORDER.

Each row cites either a ruling (by the labels above, the grammar, or a docs verb rule), a
master's answer (MASTER), or a named choice, written NC<n>. A named choice is the dispatcher's
provisional answer, carried as a question for the master in section 6; no row lacks a source.
All 26 JSON examples are the table 1 section 4 JSON-like view over the same values; stored
bytes follow the record grammar of table 3 section 2.1 with the mechanical fields of section
2.2.

## 1. Common shape of every record

### 1.1 Mechanical fields on every record of every container

Ruling: R-TIME (a birth time, a change time with how, and a version on every record); the
names open with an underscore at A35RO H; the clock is one universal reading finer than a
second and the caller is an optional pair at A35RO I; a trace is named by the record's name
and the version it replaced at R-TRACE. The spellings follow table 1 section 1.1; table 3 pins
the stored form.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | written once by the shared logic at the first write from the clock handed in; a migrated record omits `_born` and `_changed` from its stored bytes where no time is known (this table's view shows null), never an invented time (MCHECK answer twelve) | `"2026-12-25T09:00:00.000001Z"` | R-TIME; A35RO H; R-MAP (a migrated record carries only what is known) |
| `_changed` | only by its own acts (every write) | every write that changes the record sets it to the clock reading; equals `_born` at birth | `"2026-12-25T10:05:00.000300Z"` | R-TIME |
| `_change` | only by its own acts (every write) | how the last change came, one of `changed`, `wrong`, `not_said`; `not_said` at birth and on a write that is no correction; a correction sets `changed` or `wrong`, its why going on the trace and not on the record | `"changed"` | R-TIME; R-RULES (a correction's why goes on the trace); CORR (6), (16) |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place, never decreased; the trace is named by the record's name and the version it replaced | `3` | R-TIME; R-TRACE (the trace's name) |

The shared logic adds these four mechanical fields to every record of every container; a
container's declaration does not list them in its `fields` lines (table 3 section 4.2; table 1
section 1.3), and each container's table in section 3 opens with its four mechanical rows,
citing this section. No docs container has a record lifecycle status with moves: every docs
declaration carries no moves lines, and `rule.status` is a content enum changed in place with
a trace (3.3). `_change` carries the correction how and the shared logic writes it as on every
container.

### 1.2 Printing a doc: blocks in grammar order, entries by name

Ruling: R-ORDER (the human's ruling of 2026-12-25): the docs keep no order of their own. No
`skeleton` field on the doc record, no position field on any piece, and no `final_newline`
field: a doc is one record `<repo>/<slug>` with its header as fields and its pieces records
inside it, its addresses kept on every surface. A doc prints its blocks in the grammar's block
order (the order number each block line of the docs grammar carries, GRAMMAR section 6 and the
table of 3.0), and the entries of a block by name. Gone with the order: the author's own order
of entries inside a block, comments inside a doc, placing an entry first or after another, and
finding an entry by its place (`#N`); an entry with no name gets a generated id (NC5; question
1). The docs placing flags and the address by place leave the docs verbs, listed as intended
changes in W9. The A32 merged list item 6 that said the doc's own record holds its header and
skeleton is amended by R-ORDER.

A doc's header renders from the doc record's fields: the `@doc <kind> <slug>` line and the
eight header fields in GRAMMAR's order. Each block present in the doc's piece records renders
at its grammar order number with its marker line, and its entries render by name. A block has
a record of its own only where it holds fields of its own (R-ORDER): the map blocks
`member_source` (fields `pattern` and `sources`) and `rule` (its thirteen fields), and the
list-block entries in their own containers. A list block's marker line `@<name>` holds no
fields of its own and has no record; it prints above the block's entries. A list block with no
entries has no record and no stored marker. A keyless or legacy list entry is a record named
by a generated id (NC5; question 1), addressed by that id. No piece carries a position field,
and no blank line, comment line, or other formatting line is a stored fact. Whether a doc ends
with a newline is no stored fact (MASTER reading, not ruled): the extension prints a doc with
one closing newline (NC21; question 18). The entries of `layers` and `stages` may be printed
by their `order` field (dispatcher's choice; MASTER reading; NC21; question 18). Thus every
printed line of a doc belongs either to the doc header, to exactly one piece record, or to the
rendering of a block marker or blank separator the extension inserts.

### 1.3 Declaration records and the three rules

Every docs container is a declaration record in the docs module's reserved area of its own
namespace, identified by module, parent, and name, names unique per parent; the extension
ships its declarations and its install writes them (R-DECL; R-RULES). The declaration's stored
spelling is table 3's (sections 4.2 to 4.4): a record like any other, carrying `module`,
`parent` (the empty string `""` at top level), `name`, `description`, `minting`, `fields`
(one line per declared field in today's field grammar: name, required or optional, line,
block, list, one-of, default, and the trailing word `never` where the field never changes),
`moves` (one line per status move; none for docs), and the removal rule's line `remove`:
`"free"` components: every docs container except `pitfalls` declares `remove: "free"` (a
removal is allowed and the removed name is free again, born at the version after its last one
with the removal record given way in the same write and older traces kept), `pitfalls` carries
no `remove` line (a removal is allowed and its id stays retired; RULED26 ruling two); it has no
`kinds` field. Every docs container also declares `original`, an optional block never (added to
all 25 shipped declaration files, MC7 2186bb8a), holding an unknown grammar field or block or
carried old content, never changing after migration (MCHECK answer one; RULED26 ruling one). The four mechanical fields follow
the declared fields in stored text and are filled by the shared logic; they are not listed in
`fields` (table 3 sections 2.1, 4.2, 4.4). The three rules a declaration states, and how the
docs declarations state them:

- A field that never changes: the trailing word `never` on the field's line plus each field
  row's way of change. In every docs container `_born` never changes by 1.1, and the key's
  own declared fields never change: the doc's `slug` and `repo`, a rule's `id`, an entry's id
  or natural or composite key fields, a repo version's `repo`. The shared logic refuses a
  write that changes one.
- The moves of a status: none. No docs container has a record lifecycle status with moves,
  and every docs declaration carries no moves lines. The docs grammar's `kind` is a field
  whose value is one of the eight document kinds, not a record status; a document kind is a
  doc field changed in place with a trace only by `ctx docs write --replace` (NC9; question 7).
  `rule.status` is a content enum changed in place with a trace, not a record lifecycle.
- The removal rule: the declaration's third rule is the line `remove`: `"never"` (never
  removed), `"free"` (removed and the name free again, born at the version after its last
  one, the removal record given way in the same write while older traces stay), or absent
  (removed and the name retired; table 3 section 4.3; RULED26 ruling two). The docs'
  containers whose names today's verbs give back declare `remove: "free"`: 24 of the 25,
  every container except `pitfalls`. `pitfalls` carries no `remove` line, so a removed
  pitfall's id stays retired, never recycled. The shared write plan reads the declaration:
  a free name is recreated at the next version with the removal record given way in the
  same write and older traces kept; a retired name still refuses. The eight document kinds
  are the `kind` field's fixed one-of set in GRAMMAR, kept by the grammar's own audit and
  write verbs (DOCSM R1, R7, R18, R23), and a kinds list is not a declaration rule.

This table's descriptive declaration lines keep the docs grammar's own type words (`word`,
`text`, `list`, `enum`, `int`, `id`, `bare`, `bool`) and presence words (`required`,
`optional`, `new`); in the stored declaration record's `fields` lines they are spelled in
table 3's field grammar: required or optional, line (or block for a block scalar), list,
one-of a|b, default, and trailing never; field names, presence, and one-of sets stand
(NC1; question 1). Each container's declaration line in section 3 states each field's type
and presence. A declaration written by the installer is untraced in this wave (A35RO H;
R-DECL); ctx's own builtin declarations, none of them docs, are written by init and migrate.

## 2. The docs write path and the conversion

### 2.1 The write path of part 8

Ruling: R-WRITE; DOCSM R1 and R18; the step four acceptance criterion at most three program
starts by the launch log. One docs command is one list of record writes, one condition, and
one fingerprint over the assembled doc.

| rule | what it requires | ruling or named choice |
| --- | --- | --- |
| W1 one listing and one batched read | A docs write reads its repo in one scan or one batched read: one listing of the repo's prefix and one batched read of many under the shared logic's size budget, about one to three program starts a write, against about twelve today and about three hundred ninety record by record. It does not read one get per record or per doc. The list-plus-batched-read split is a named choice (NC16; question 13). | R-WRITE; DOCSGROUND FOUND 10, QUESTION 7; CODE QUESTION 15; DOCSM R1; NC16 |
| W2 assemble, edit, audit | The extension assembles each doc's bytes from its doc, member_source, rule, and entry records, printing blocks in grammar order and entries by name (1.2), runs the unchanged edit engine and the repo audit over the assembled tree, and validates the repo's ids as today. The codec sits in the corpus layer; the edit, audit, entity, query, nudge, and grammar engines stay as they are (NC16; question 13). The master's check names the accepted limit: the private door carries whole records and no granular form, so the docs extension keeps its edit engine and writes its own stretch edits over the assembled doc; accepted for this wave (MASTER). | DOCSGROUND FOUND 7; DOCSM R1, R18; R-DOC; R-ORDER; NC16; MASTER |
| W3 split and diff | The edited doc is split back into its records; only records whose stored fields change are in the write list. A record whose bytes equal what stands is absent from the list and leaves no trace. A removed block, entry, or doc is a removal item with its non-empty reason, taken from the removal act's required `--reason=<text>` (NC15; question 12); `ctx docs write --replace` takes `--reason=<text>` when it drops a piece, and applies it to every piece it removes. A result equal to the stored doc writes nothing and answers unchanged. The dry run validates every planned doc and changed or removed piece record name against the naming rule (4) before it answers nothing written, so an inadmissible name, an old `.md`-suffixed record name among them, refuses rc 1 instead of passing while the real write refuses (`write::check_planned_names`; `write::check_planned_name`; `address::name_ok`; a direct write-pipeline check, the multi-doc sweep, and `ctx docs remove --dry-run` validating its doc and pieces alike). | R-TRACE (point five: equal bytes leave no trace); DOCSM R18; NC10; NC15 |
| W4 one list of record writes | All records one docs command changes, including the repo version record, go through the private door as one list of record writes, all or nothing. The shared logic fills the mechanical fields, checks each record against its declaration, checks each removal's non-empty reason, keeps one trace per change in place, and builds the driver's batch itself; the extension never writes a raw bundle or storage lines. | R-DOOR; R-WRITE; R-TRACE; DOCSM R18; NC15 |
| W5 one condition | The list is conditioned on the one repo version record's `_version` the write read, in place of one condition for every doc. A repo whose `repo_version` record is absent gets a create-only item `if-version=absent` in the same list, born at version 1 (NC7; question 5). A conflict (`ERR_CONFLICT`) or a changed repo version fails the whole list and the pipeline retries from the read, bounded at five attempts, then refuses rc 1 with the conflict line. A create-only conflict (`ERR_ENTITY_EXISTS`) on the repo version record retries from the read within the same five attempts (another writer's record now stands); a create-only conflict on any other record refuses at once. No lock spans calls. | R-WRITE (one repo version record conditioning each write); DOCSM R18; R-DOOR; NC7 |
| W6 one repo version record | One small record per repo in container `repo_version`, key `repo_version/<repo>/version`, fields `repo` and `version`. Conversion creates one for each repo that holds docs, at `version: 1` and `_version: 1`; a repo's first docs write with no record creates it create-only at the same two values (NC7; question 5). Every docs write that changes something raises its `version` and its `_version` by one in the same write list and leaves one trace on the repo version record; a write that changes nothing does not raise it and writes nothing. The condition is on `_version` since the private door conditions on a record's version; the shared logic guarantees `version` equals `_version` on every write and refuses a write where they differ. | R-WRITE; NC7; NC10; R-DOOR |
| W7 the fingerprint from the printed doc | The extension computes the doc's sha256 from the doc as the extension prints it, in docs-core, with code of its own and no dependency (NC16; question 13). No fingerprint is stored on the doc record (NC16). The fingerprint changes once at the migration and holds after (MASTER reading, not ruled; R-ORDER); the code graph reads every doc again once after the migration (R-ORDER). `ctx docs read --hash` prints the logical address and that sha256. `ctx docs read` prints the doc as the extension prints it. The help on the hash and the words of R27 and R28 change accordingly. | R-WRITE; R-TEXT; R-ORDER; DOCSGROUND FOUND 8; DOCSM R27, R28; NC16 |
| W8 the launch cost | A docs write starts at most three programs: the one listing, the one batched read, and the one private door write list (the extension's scratch and the shared logic run in process). | step four acceptance criterion; R-WRITE; DOCSGROUND FOUND 10 |
| W9 the same printed text, intended changes listed | The docs verbs keep today's printed answers except the intended changes of R-TEXT and R-ORDER: the read help and R27, R28 on the fingerprint from the doc as printed; the doc's printed order, blocks in grammar order and entries by name (so a doc may print differently after the migration; the fingerprint changes once at the migration and holds after; the code graph reads every doc again once after the migration); the placing flags leaving the docs verbs (`--after=<key>` and `--first` on `ctx docs entry`, `ctx docs pitfall`, `ctx docs rule`, and `ctx docs section`, and the default place of an absent block), with the `--after` and `--first` help lines gone; the address by place `#N` leaving `ctx docs entry` (a keyless or legacy entry is found by its generated id); the uninstall question's piece count; the new refusals naming `ctx migrate` before the migration; the new `--reason=<text>` flag and its refusal on the removal verbs (`ctx docs entry ... --remove`, `ctx docs pitfall ... --remove`, `ctx docs rule ... --remove`, `ctx docs section ... --remove`, `ctx docs write --replace` when it drops a piece, `ctx docs remove`), with their usage lines (NC15; question 12); the refusal of an in-place key-field edit (NC4; question 3) and of a duplicate block name (NC6; question 4); the install hook's acceptance line over an unconverted corpus instead of its rc 2 index refusal (NC18; question 15); and the help and usage lines that follow. The installer's rhythm records are an intended change of the extensions' machinery, not of any docs verb's printed text: an install or update writes the extension's two rhythms as records of the rhythm module's container keyed `docs-discipline/<name>` and an uninstall removes them, untraced in this wave like the declarations the installer writes, and no docs verb prints differently for it (A40 rhythms ruling, point two; section 2.2 rule 1). The sweep's and leftovers check's wording about documents changing is the unit module's and storage's text, not the docs extension's. The docs nudge binds `scope-in-hand` and `load-end`, and no longer the conclusion, and reads the unit's scopes in hand as JSON data through the kept JSON read `ctx unit task list <unit> --status=progress --json` wherever today's verb has it (`get`, what refers, and the lists of scopes and findings among them), parsing no printed text (A35RO E; table 4; MASTER point SIX). | R-TEXT; R-DOC; R-ORDER; A35RO E, G; A40; MASTER; NC15; NC18 |

Named limit for this wave: the private door carries whole records and no granular form, so an
extension still writes its own stretch edits over the assembled doc where the thirteenth
corrections verdict hoped the shared layer would hold the granular forms; accepted for this
wave, the docs extension keeping its edit engine (W2; MASTER; CORR (13)).

An op the docs extension writes for a doc removal: `ctx docs remove <repo> <slug>
`--reason=<text>` removes the doc record and its member_source, rule, and entry records as
removal items, every one of them carrying that reason in its `why` and its trace; under
R-TRACE point four each address answers removed and why; the 24 containers whose names
today's verbs give back declare `remove: "free"`, so a removed doc name can be created
again by `ctx docs new` and a removed entry's name can be written again, born at the version
after its last one with the removal record given way in the same write and older traces kept;
`pitfalls` carries no `remove` line so a removed pitfall's id stays retired (RULED26 ruling
two). An uninstall that deletes removes the module's whole namespace and frees its names
(A35RO G; CORR (4), (18)).

### 2.2 The conversion of part 7

Ruling: R-CONVERT; A35RO A; R-MIGRATE; R-TEXT; R-DOC; M20 PART 7.

1. The docs extension declares data format 2 over the 1 it ships (docs-discipline 1.15.1
   declares 1 since release 0.95.0), bumps its version to 1.16.1 in both the module file and
   the extension manifest (a MINOR payload bump under the version ceiling; table 4 question 6),
   and declares the five hook lines `scope-in-hand`, `load-end`, `install`, `uninstall`, and
   `upgrade`. Table 4 section 4 is the single home for the hook block: the module file carries
   `# hook: scope-in-hand bin/docs lifecycle scope-in-hand`,
   `# hook: load-end bin/docs lifecycle load-end`,
   `# hook: install bin/docs lifecycle install`,
   `# hook: uninstall bin/docs lifecycle uninstall`,
   `# hook: upgrade bin/docs lifecycle upgrade`, `# data-format: 2`, and `# version: 1.16.1`.
   The extension's two rhythms (`docs-authoring` and `docs-drift` under
   `.contexture/extensions/rhythms/`) are written as records of the rhythm module's container
   keyed `docs-discipline/<name>` by the installer on install and update (extension derived
   from the key and `status: in_use`, RULED26 ruling three), and removed by its uninstall,
   untraced in this wave like the declarations it writes (A40 rhythms ruling, point two;
   MCHECK answer eleven; table 1 section 2.11); no command writes an extension's or the
   builtin's copy, and none of the docs extension's own verbs writes or removes a rhythm
   record. `ctx migrate` runs the upgrade hook under the held freeze and before the format
   switch.
2. The hook converts the old corpus and hands its record writes back, never writing as a
   child: migrate itself captures the lists (one per doc in the private door's wire form)
   and lands them through the shared record door with the freeze's pass held as a value, no
   hook told the pass (MC2/MC7; table 4 Q4). The hook's hand-back grouping as one list per
   doc is a named choice (NC17; question 14) aligned with CODE QUESTION 1's provisional and
   table 4's hook contract; the ruling names only that the hook hands its writes back and
   migrate lands them. The docs grammar stays the extension's own; the core carries no copy
   of it. A refused landing leaves the step unstamped and `record.format: 1`, so a rerun
   resumes. `ctx migrate --dry-run` starts each upgrade hook only in a scratch copy of
   `.contexture` under `.contexture/tmp/migrate-preview-<pid>-<module>` with
   `CTX_MIGRATE_DRY_RUN=1`, relays its issues on stderr, and removes the copy (MC7 2186bb8a).
3. The new docs version installs over a corpus not yet converted; every other command at
   format 1 refuses with `ctx: this workspace is at record format 1; run ctx migrate to move it
   to format 2 first (ERR_INVALID_TRANSITION)` until the migration has run. A workspace at
   format 1 admits only `ctx migrate`, the extension verbs `install`, `update`, and `list`,
   the extension catalog verbs `add`, `update`, and `list`, `--version`, every help form (a bare
   listed module word printing its help included), and the private hook reads (`ctx _data root` under
   `CTX_HOOK_POINT=install` and `root`, `get`, `list`, `scan`, `search` under
   `CTX_HOOK_POINT=upgrade` while the freeze is held; step six lane 2 a1c52130). The new docs
   version's install hook accepts an unconverted corpus: it reads the install record's data
   format behind its manifest's, writes one line saying `ctx migrate` is owed, and does not
   refuse rc 2 through its today `ctx docs query --index` call (NC18; question 15; DOCSGROUND
   QUESTION 3).
4. The conversion lands each old doc as one `doc` record, one `member_source` record for a
   `@member_source` map block, one `rule` record per `@rule`, one entry record per list entry
   (a pitfall in `pitfalls`, a keyless or legacy entry with a generated record id, NC5), and
   the repo's `repo_version` record at `version: 1` and `_version: 1`; a list block's marker
   holds no fields of its own and gets no record, and a bare marker with no entries is dropped
   by design and counted. The proof of step four is counts of every kind of piece adding up
   against step one's census with what is dropped by design named and every old docs address
   and pointer answering, not a byte-equal rebuild (R-ORDER); the dry run lists every rename
   and every drop and counts every kind of piece. A key whose normalized segment ends with the
   namespace suffix `.md` loses it in the record name (section 4), the shown field kept and the
   rename listed. A doc prints its blocks in grammar order
   and entries by name; the code graph reads every doc again once after the migration, and
   the fingerprint changes once at the migration and holds after (R-ORDER; MASTER reading).
   Converted records land by the migrated path of step six: their unknown `_born` and
   `_changed` are omitted from the stored bytes (null in the view alone), `_change` is
   `not_said`, and `_version` is 1 (MCHECK answer twelve; MC2 98a938ab).
5. The conversion passes over every failing doc, lands it as it stands, and names each piece
   with what is off and the docs command that puts it right once migration ran; the
   migration never stops on a doc that does not fit, and no fix line tells to edit the old
   doc (RULED26 ruling one, amending A33's point four; MC7 2186bb8a). The seven cases:
   - a duplicate block name is one block with both sets of entries, the marker kept on the
     doc record as `original`, named as a duplicate block with its fix;
   - a duplicate key or id takes the lowest free counter by the renaming rule, the first
     keeping the plain name, the rename listed, and the issue names duplicate key or id;
   - a missing required field, a value outside its set, or a wrong shape lands with what it
     holds (lenient validation, no command acting on records by A33; `plan_migrated` takes
     declared fields without required/one-of/shape validation), the issue and audit naming
     field, value, and what is off;
   - a header repo unlike its address keeps the address repo, the old header line kept in
     the doc's `original`, the issue naming the mismatch;
   - an unknown grammar field or block is kept in the record's `original` and named;
   - the old fix lines telling to edit the old doc are gone; every fix is a post-migration
     docs command (for an `original` issue a compound `ctx docs remove ... --reason=... && ctx
     docs write ... < doc`, since `original` is declared never and `write --replace` refuses
     dropping it; duplicate/defect fixes use `ctx docs rule`, `pitfall`, `entry`, `header`,
     or `write --replace` as named);
   - a non-doc file under the corpus root is left in place untouched and named by the dry run
     and by `ctx docs audit` with no docs command.
   `ctx migrate --dry-run` names the same issues, and `ctx docs audit` names each converted
   piece after migration with `<piece>: <what>; fix: <docs command>` (RULED26 ruling one; MC7).
   A non-canonical field syntax is not a conversion issue: the extension prints fields
   canonically and the source syntax is dropped and counted (NC8; question 6).
6. Every old doc's content lands: the header fields in the doc record, each rule, pitfall,
   list entry, and member_source record; an unknown grammar field or block lands in the
   record's `original`; the author's order of entries inside a block, comments and blank lines
   inside a doc, and any bare empty list block marker are dropped by design and counted; no
   skeleton, no position, and no final newline are stored (R-ORDER); the migrated records
   carry no literal time (the old `2026-12-25T00:00:00.000000Z` literal is gone from
   conversion, split, and write): an unknown `_born` and `_changed` are omitted from the
   stored bytes and read null in the view alone, `_change: "not_said"`, and `_version: 1`
   (R-MAP; R-TIME; MCHECK answer twelve; MC2 98a938ab). A declaration of the docs extension is
   born at the migration with known times.

## 3. The containers and their fields

### 3.0 The container summary

Twenty-five containers: the doc record, one `member_source` container for the map block
`member_source`, the `rule` container, one container per list block schema for its entries
(twenty-one), and the `repo_version` container. A block has a record of its own only where it
holds fields of its own (R-ORDER): `member_source` and `rule` hold fields of their own and
keep their containers; a list block's marker line holds no fields of its own and gets no
record, its marker printing from the entries present in its container. A record's name is its
address without the module; the docs extension maps the docs' own logical addresses to record
names in its own code (R-DOC; R-NAME; section 4). The count, the per-block split, and the
declaration vocabulary are named choice NC1 and question 1.

| container | parent | minting | key | holds | ruling or named choice |
| --- | --- | --- | --- | --- | --- |
| `doc` | none | given | `<repo>/<slug>` | the doc record: `kind`, `slug`, the eight header fields | R-DOC; R-ORDER; R-NAME; R-DECL; R2; NC9 |
| `member_source` | `doc` | given | `<repo>/<slug>/member_source/member_source` | one record per doc's `@member_source` map block: `pattern`, `sources` | R-DOC (other blocks); R-ORDER; GRAMMAR `member_source`; R-DECL; NC3 |
| `rule` | `doc` | given | `<repo>/<slug>/rule/<id-renamed>` | one record per `@rule` block: shown `id`, the thirteen rule fields | R-DOC (rules); R-RENAME (a two part id, slash to dash); R-NAME; NC12 |
| `responsibilities` | `doc` | given | `<repo>/<slug>/responsibilities/<id-renamed>` | entries of `@responsibilities`: bare `text`, `id` | R-DOC (list entries); GRAMMAR; R21; R22; NC4; NC5 |
| `contract` | `doc` | given | `<repo>/<slug>/contract/<id-renamed>` | entries of `@contract`: `rule`, `id`, `evidence`, `detail`, `absence_scope` | R-DOC; GRAMMAR; R21; R22; NC4; NC5 |
| `dependencies` | `doc` | given | `<repo>/<slug>/dependencies/<target-renamed>` | entries of `@dependencies`: `target`, `nature`, `why` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `edges` | `doc` | given | `<repo>/<slug>/edges/<direction-key-renamed>` | entries of `@edges`: `direction`, `via`, `key`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `pitfalls` | `doc` | given | `<repo>/<slug>/pitfalls/<id-renamed>` | entries of `@pitfalls`: `id`, `summary`, `class`, `severity`, `trigger`, `consequence`, `evidence` | R-DOC (pitfalls); GRAMMAR; R21; R22; NC4 |
| `patterns` | `doc` | given | `<repo>/<slug>/patterns/<name-renamed>` | entries of `@patterns`: `name`, `mechanic`, `where`, `gotcha`, `diverges_from_convention` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `see_also` | `doc` | given | `<repo>/<slug>/see_also/<ref-renamed>` | entries of `@see_also`: `ref`, `why` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `members` | `doc` | given | `<repo>/<slug>/members/<name-renamed>` | entries of `@members`: `name`, `note`, `sources` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `components` | `doc` | given | `<repo>/<slug>/components/<name-renamed>` | entries of `@components`: `name`, `repo`, `kind`, `stack`, `responsibilities`, `sources` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `layers` | `doc` | given | `<repo>/<slug>/layers/<name-renamed>` | entries of `@layers`: `name`, `order`, `responsibilities`, `allowed_dependencies`, `path_patterns` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `stages` | `doc` | given | `<repo>/<slug>/stages/<stage-renamed>` | entries of `@stages`: `stage`, `order`, `description`, `evidence` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `deployables` | `doc` | given | `<repo>/<slug>/deployables/<name-renamed>` | entries of `@deployables`: `name`, `type`, `runtime`, `entrypoint`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `data_flow` | `doc` | given | `<repo>/<slug>/data_flow/<from-to-renamed>` | entries of `@data_flow`: `from`, `to`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `dependency_rules` | `doc` | given | `<repo>/<slug>/dependency_rules/<id-renamed>` | entries of `@dependency_rules`: `rule`, `evidence`, `detail` (grammar key none, generated record id) | R-DOC; GRAMMAR; R21; NC4; NC5 |
| `run` | `doc` | given | `<repo>/<slug>/run/<step-renamed>` | entries of `@run`: `step`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `build` | `doc` | given | `<repo>/<slug>/build/<step-renamed>` | entries of `@build`: `step`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `test` | `doc` | given | `<repo>/<slug>/test/<step-renamed>` | entries of `@test`: `step`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `debug` | `doc` | given | `<repo>/<slug>/debug/<step-renamed>` | entries of `@debug`: `step`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `observability` | `doc` | given | `<repo>/<slug>/observability/<step-renamed>` | entries of `@observability`: `step`, `evidence`, `detail` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `areas` | `doc` | given | `<repo>/<slug>/areas/<area-renamed>` | entries of `@areas`: `area`, `axis`, `overview`, `points_to` | R-DOC; GRAMMAR; R-RENAME; NC4; NC11 |
| `caveats` | `doc` | given | `<repo>/<slug>/caveats/<id-renamed>` | entries of `@caveats`: `id`, `text` | R-DOC; GRAMMAR; R21; R22; NC4 |
| `repo_version` | none | given | `repo_version/<repo>/version` | one record per repo: `repo`, `version`, the write guard of part 8 | R-WRITE; NC7; NC13 |

All twenty-five containers are declared with minting `given`: the docs extension draws a new
entry's id itself (R22: `<slug>-<letter>-<token>`), the doc keys are the doc addresses that
already pass the key rule (R2) or are renamed through the one renaming rule (NC20; question
19), the member_source and rule names come from the grammar, and the repo version key is the
repo's. A keyless or legacy entry's record name is a generated id drawn by that same docs
extension draw (R-ORDER; MASTER; NC5; question 1). No docs container asks the shared logic to
generate an id, so the id grammar (`<slug>-<letter>-<token>`, numbered forms, never recycled)
stays the docs extension's own (R22; NC1; question 1). Each container's declaration record is table 3's spelling: it carries
`module: "docs"`, `parent` as in the table with `""` at top level, its `name`, its
`description`, its `minting: "given"`, its `fields` lines (one per declared field, with the
trailing `never` on a field that never changes), its `moves` lines (none for docs), a `remove: "free"` line on the 24 containers whose names
today's verbs give back, no `remove` line on `pitfalls` (its id stays retired; RULED26 ruling
two), and the optional block never field `original` on all 25 (MC7 2186bb8a); it has no
`kinds` field. The four mechanical fields are added to every record by the shared logic and
follow the declared fields in stored text; they are not listed in `fields`. `_version` is
never in a `never` list: every write raises it (1.1). The eight header fields are `repo`,
`role`, `description`, `sources`, `keywords`, `upstream`, `parent`, and `children`.

The grammar's block orders: a doc prints its blocks in this order (R-ORDER; 1.2), and its
entries of a block by name, except that the entries of `layers` and `stages` may print by
their `order` field (dispatcher's choice; NC21; question 18) (GRAMMAR `#% block ... order=<N>`;
DOCSM R21, R24):

| order | block | container |
| --- | --- | --- |
| 1 | `responsibilities` | `responsibilities` |
| 2 | `contract` | `contract` |
| 3 | `dependencies` | `dependencies` |
| 4 | `edges` | `edges` |
| 5 | `pitfalls` | `pitfalls` |
| 6 | `patterns` | `patterns` |
| 7 | `see_also` | `see_also` |
| 8 | `member_source` | `member_source` |
| 9 | `members` | `members` |
| 10 | `rule` | `rule` |
| 11 | `components` | `components` |
| 12 | `layers` | `layers` |
| 13 | `stages` | `stages` |
| 14 | `deployables` | `deployables` |
| 15 | `data_flow` | `data_flow` |
| 16 | `dependency_rules` | `dependency_rules` |
| 17 | `run` | `run` |
| 18 | `build` | `build` |
| 19 | `test` | `test` |
| 20 | `debug` | `debug` |
| 21 | `observability` | `observability` |
| 22 | `areas` | `areas` |
| 23 | `caveats` | `caveats` |

### 3.1 `doc`

Declaration: name `doc`, parent none (`parent: ""`), minting given, key `<repo>/<slug>`;
field lines with type and presence: `kind` (word, required, one-of the eight kinds), `slug`
(word, required, never), `repo` (word, required, never), `role` (word, optional),
`description` (text, required), `sources` (list, optional; required on the kinds in 3.1's
paragraph), `keywords` (list, optional; required on the kinds in 3.1's paragraph), `upstream`
(text, optional), `parent` (word, optional), `children` (list, optional), `original` (block,
optional, never); no `skeleton` and no `final_newline` field (R-ORDER); no moves lines; a `remove: "free"` line (a doc
may be removed with a reason and a trace); no `kinds` field; the four mechanical fields follow
the declared fields. The doc record is the top-level record of a doc; every other container's
records sit inside it at `<repo>/<slug>/<container>/<id-renamed>` (R-DOC; R-NAME).

The example value column of every field table in section 3 pins that field's shape and a
short value; the stored record in section 5 holds the same fields, with fuller values where
a row's value is shortened. The header fields are the `@doc <kind> <slug>` line's two words
and the eight header fields in GRAMMAR's order: `repo`, `role`, `description`, `sources`,
`keywords`, `upstream`, `parent`, `children`. Presence follows GRAMMAR's `#% header` lines
and the two `#% requires` lines:
`sources` is required on kinds capability, structural, cross-cutting, catalog, and
conventions; `keywords` is required on capability, structural, cross-cutting, catalog, and
operational; `description` and `repo` are required on every kind; the other header fields are
optional. Every field also changes by the whole-doc rewrite `ctx docs write --replace`
(R23), which is named once in the acts of each row as "rewrite".

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `null` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `null` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `kind` | in place with a trace | `ctx docs new` and `ctx docs write` create; `ctx docs write --replace` changes the doc record's `kind` in place with a trace; `ctx docs header` refuses a kind change; `ctx docs remove` removes the doc record | `"operational"` | GRAMMAR kinds and `@doc` line; R23 (a kind change is a rewrite); NC9; question 7 |
| `slug` | never | the shown slug of the `@doc` line; a different slug is a different doc record (a move is remove and create); a doc whose slug the key rule refuses is refused at its first write, and an existing doc whose slug the widened key rule refuses is renamed at conversion (NC20; question 17) | `"operations"` | R2; R-NAME; R23 (write requires the `@doc` line to name the slug); NC9; NC20 |
| `repo` | never | the shown repo of the header; a repo change is a move | `"workspace"` | GRAMMAR header `repo` required; R23 (header refuses a repo change); DOCSM R2; NC9 |
| `role` | in place with a trace | `ctx docs header --role=<value>` or `--unset=role`; rewrite | `null` | GRAMMAR header `role` optional; DOCSM R23; R24 |
| `description` | in place with a trace | `ctx docs header --description=<value>`; rewrite | `"The workspace operations: the runtime, the native build, the machine installer and ctx init, the drawer lookup, ctx migrate, the payload apply, the fleet sync, the test pipeline, and the close gate"` | GRAMMAR header `description` required; DOCSM R23 |
| `sources` | in place with a trace | `ctx docs header --add-source=<glob>` and `--remove-source=<glob>`; rewrite; required on capability, structural, cross-cutting, catalog, conventions | `["tests/**", "install.sh"]` | GRAMMAR header `sources` and `#% requires`; DOCSM R23 |
| `keywords` | in place with a trace | `ctx docs header --add-keyword=<word>` and `--remove-keyword=<word>`; rewrite; required on capability, structural, cross-cutting, catalog, operational | `["run", "build", "test", "gate"]` | GRAMMAR header `keywords` and `#% requires`; DOCSM R23 |
| `upstream` | in place with a trace | `ctx docs header --upstream=<text>` or `--unset=upstream`; rewrite | `null` | GRAMMAR header `upstream` optional; DOCSM R23 |
| `parent` | in place with a trace | `ctx docs header --parent=<slug>` or `--unset=parent`; rewrite | `null` | GRAMMAR header `parent` optional; DOCSM R23 |
| `children` | in place with a trace | `ctx docs header --add-child=<slug>` and `--remove-child=<slug>`; rewrite | `[]` | GRAMMAR header `children` optional; DOCSM R23 |

### 3.2 `member_source`

Declaration of `member_source`: name `member_source`, parent `doc`, minting given, key
`<repo>/<slug>/member_source/member_source` (one record per doc, its fixed id the block's
grammar name); field lines with type and presence: `pattern` (text, required), `sources`
(list, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds` field; mechanical
fields after declared fields. The map block `member_source` is the grammar's only map block
besides `rule`; it holds fields of its own, so it has its own container (R-ORDER): the shared
declaration check refuses a `member_source` record missing either required field and refuses a
list block carrying them. The map block `rule` is its own record in the `rule` container. A
list block's `@<name>` marker line holds no fields of its own and gets no record (R-ORDER); it
prints above the block's entries, and a bare empty list block marker with no entries has no
record and is not stored (NC3; question 2). The separate `member_source` container is named
choice NC3 and question 2 (the count of containers is 25, NC1).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:00:00.000001Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:00:00.000001Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `pattern` | in place with a trace | `ctx docs section <repo> <slug> member_source` replaces the block; rewrite; a regex with exactly one capture group (GRAMMAR prose) | `"^([A-Za-z0-9_-]+)$"` | GRAMMAR `member_source` map block (pattern required); DOCSM R24; NC3 |
| `sources` | in place with a trace | `ctx docs section <repo> <slug> member_source` replaces the block; rewrite | `["base/.contexture/modules/**"]` | GRAMMAR `member_source` map block (sources required); DOCSM R24; NC3 |

A list block's `@<name>` marker line is not a stored field: the extension renders it from the
block's name when the block has entries in its container, and a list block with no entries has
no record and no stored marker. A `member_source` record is created or replaced by
`ctx docs section <repo> <slug> member_source`, or by `ctx docs write` and `ctx docs write
--replace`; a block prints at its grammar order (3.0) and its entries by name (1.2). The
placing flags `--after` and `--first` leave the docs verbs (W9; R-ORDER). A `member_source`
record is removed by `ctx docs section ... --remove --reason=<text>` or when `ctx docs write
--replace --reason=<text>` drops its block, the reason carried to the removal item (NC15;
question 12).

### 3.3 `rule`

Declaration: name `rule`, parent `doc`, minting given, key
`<repo>/<slug>/rule/<id-renamed>`; field lines with type and presence: `id` (text, required,
never), `directive` (enum, required, must or should or never),
`statement` (text, required), `status` (enum, required, followed or aspirational or violated),
`prevalence` (enum, required, universal or dominant or rare), `layer` (enum, required,
workspace or repo), `provenance` (enum, required, extracted or ratified), `scope` (text,
optional), `exception` (text, optional), `caution` (text, optional), `enforced_at` (list,
optional), `evidence` (text, required), `anti` (text, optional), `good` (text, optional),
`original` (block, optional, never); no
moves lines; a `remove: "free"` line; no `kinds` field; mechanical fields after declared
fields. One record per `@rule <category>/<rule-slug>` block of a conventions doc. The shown
`id` field holds the two-part id as written, e.g. `rust/tests`; the record name applies the
one renaming rule to it, the slash becoming a dash, e.g.
`workspace/conventions/rule/rust-tests`; the rule record renders its own `@rule <id>` line
from the shown `id` (R-DOC; R-RENAME; R-NAME; NC12).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:00:00.000002Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:00:00.000002Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `id` | never | the shown `<category>/<rule-slug>` at birth; an id never changes (R22); `rule` declares `remove: "free"`, so a removed rule's name is free again, born at the next version with the removal record given way and older traces kept, and an old id still resolves by its shown key (RULED26 ruling two; MC2); today's verb never enforced the not-recycled policy (DOCSM R21); `ctx docs rule` refuses an id as a field | `"git/conventional-commits"` | GRAMMAR `@rule` line; DOCSM R21, R22; R-TRACE point 4; R-RENAME; NC4; NC12 |
| `directive` | in place with a trace | `ctx docs rule --directive=<must, should, never>`; rewrite | `"must"` | GRAMMAR field `rule.directive`; DOCSM R24 |
| `statement` | in place with a trace | `ctx docs rule --statement=<text>`; rewrite | `"Use Conventional Commits (type(scope): description) for every commit message."` | GRAMMAR field `rule.statement`; DOCSM R24 |
| `status` | in place with a trace | `ctx docs rule --status=<followed, aspirational, violated>`; rewrite | `"followed"` | GRAMMAR field `rule.status`; DOCSM R24 |
| `prevalence` | in place with a trace | `ctx docs rule --prevalence=<universal, dominant, rare>`; rewrite | `"universal"` | GRAMMAR field `rule.prevalence`; DOCSM R24 |
| `layer` | in place with a trace | `ctx docs rule --layer=<workspace, repo>`; rewrite | `"workspace"` | GRAMMAR field `rule.layer`; DOCSM R24 |
| `provenance` | in place with a trace | `ctx docs rule --provenance=<extracted, ratified>`; rewrite | `"ratified"` | GRAMMAR field `rule.provenance`; DOCSM R24 |
| `scope` | in place with a trace | `ctx docs rule --scope=<text>` or `--unset=scope`; rewrite | `"All workspace and repository commit messages."` | GRAMMAR field `rule.scope`; DOCSM R24 |
| `exception` | in place with a trace | `ctx docs rule --exception=<text>` or `--unset=exception`; rewrite | `null` | GRAMMAR field `rule.exception`; DOCSM R24 |
| `caution` | in place with a trace | `ctx docs rule --caution=<text>` or `--unset=caution`; rewrite | `null` | GRAMMAR field `rule.caution`; DOCSM R24 |
| `enforced_at` | in place with a trace | `ctx docs rule --add-enforced-at=<path>` and `--remove-enforced-at=<path>`; rewrite | `[]` | GRAMMAR field `rule.enforced_at`; DOCSM R24 |
| `evidence` | in place with a trace | `ctx docs rule --evidence=<text>`; rewrite | `"git log --oneline"` | GRAMMAR field `rule.evidence`; DOCSM R24 |
| `anti` | in place with a trace | `ctx docs rule --anti=<text>` or `--unset=anti`; rewrite | `"updated files and fixed bug"` | GRAMMAR field `rule.anti`; DOCSM R24 |
| `good` | in place with a trace | `ctx docs rule --good=<text>` or `--unset=good`; rewrite | `"fix(auth): handle expired token in refresh flow"` | GRAMMAR field `rule.good`; DOCSM R24 |

A rule is created by `ctx docs rule` with its required fields (`directive`, `statement`,
`status`, `prevalence`, `layer`, `provenance`, `evidence`) or by `ctx docs write` or
`ctx docs write --replace`; removed by `ctx docs rule --remove --reason=<text>`,
`ctx docs section ... --remove --reason=<text>` on its block, `ctx docs write --replace
--reason=<text>` when the rewrite drops it, or `ctx docs remove --reason=<text>` (DOCSM R24;
NC15; question 12). Field values render canonically by value, not from stored syntax: a text
value with a newline renders as a block scalar, a one-line text quoted, lists bracketed, and
word, enum, int, id, and bare values as the grammar's edit engine renders them; a hand-written
doc whose field syntax was not canonical has no stored form bit to keep it: the extension
prints it canonically and the conversion drops the source syntax and counts it, with no
failure (NC8; question 6).

### 3.4 The list-block entry containers

The twenty-one list-block containers share one record shape: parent `doc`, minting given, one
record per entry of that block, key `<repo>/<slug>/<block>/<id-renamed>`, the block's grammar
fields beside the four mechanical fields; no moves lines; a `remove: "free"` line; no
`kinds` field. A list block's marker line gets no record of its own (R-ORDER): the block prints
at its grammar order with its marker when its container holds entries, and its entries print
by name. A table below gives each container's declaration and field rows. The shared rules for
all twenty-one:

- The record id is the one renaming rule applied to the entry's grammar key value: `id` for
  an id-keyed block; the first field's value (`target`, `name`, `ref`, `stage`, `step`,
  `area`) for a field-keyed block; `<from>><to>` for `data_flow` and `<direction>:<key>` for
  `edges` for a composite-key block. Every character the key rule refuses, a character
  outside ASCII letters, digits, `. _ -` (including a space, slash, `>`, `:`, apostrophe, `#`,
  or any non-ASCII byte), becomes a dash under the one renaming rule of section 4, widened by
  A35RO G to a leading dash or underscore, a trailing dot, and a Windows reserved name, with a
  collision counter, a case-twin guard, and a length cap (R-RENAME; R-DOC; A35RO G; NC11;
  question 11). The shown key stays in its grammar fields.
- A keyless block (`dependency_rules`) or a legacy keyless entry in any list block has a
  generated record id drawn by the docs extension's own id grammar (R22: `<slug>-<letter>-<token>`,
  numbered forms, never recycled), fixed at birth or conversion and never renumbered or
  changed; its address is that id: `docs#<repo>/<slug>/<block>/<id>` and the entry verb's key
  is the generated id. The address by place `#N` leaves the entry verb as an intended change
  (R-ORDER; W9; R21), and no `#` enters a key. `ctx docs ids` does not change a record name in
  place: for a keyless contract rule or responsibility it removes the generated-id record and
  creates the id-keyed record `<slug>-<letter>-<token>` in one write list, with the fixed
  removal reason "keyed by ctx docs ids" on its trace under R-TRACE point 4; the removed
  generated-id address answers removed and why, and the new keyed record answers at its
  id-keyed address (R-ORDER; R22; NC5; question 1).
- A key field, the id field and the natural or composite fields that mint the record id, never
  changes in place: the docs verbs' field check refuses an in-place edit that would rename a
  record; the change is a new entry created and the old removed in one write list, never an
  in-place rename (CORR (19): a name never correctable; R-NAME; NC4; question 3). Every other
  field changes in place with a trace through the block's entry verb (for `pitfalls`, `ctx
  docs pitfall` is the shorthand of `ctx docs entry ... pitfalls`), or by the whole-doc
  rewrite `ctx docs write --replace` (DOCSM R21, R23, R24).
- Creation is `ctx docs entry <repo> <slug> <block> [--<field>=...]` (an id-keyed block mints
  a new id by R22 unless `--id` names one, in either form; a keyless block draws a generated
  record id by NC5), or `ctx docs pitfall` for `pitfalls`, or `ctx docs write` / `write
  --replace`. Removal is `--remove --reason=<text>` on the entry verb (the 24 containers
  whose names today's verbs give back declare `remove: "free"`, so the removed name is free
  again, born at the next version with the removal record given way in the same write while
  older traces stay; `pitfalls` carries no `remove` line so a removed pitfall's id stays
  retired, never recycled; RULED26 ruling two; today's note that an id is not recycled was
  policy the verb did not enforce, DOCSM R21), `ctx docs section --remove --reason=<text>`
  on the whole block, `ctx docs write --replace --reason=<text>` of the doc when it drops an
  entry, or `ctx docs remove --reason=<text>` (NC15; question 12). The placing flags
  `--after=<key>` and `--first` leave the docs verbs (W9; R-ORDER): an entry prints in its
  block by name, and no placement is stored (1.2; DOCSM R21, R24).
- A field value renders canonically by value: an entry's text value with a newline renders as
  a block scalar, a one-line text quoted, lists bracketed, and word, enum, int, id, and bare
  values as the grammar renders them; no stored form bit preserves a non-canonical syntax, so
  the source syntax is dropped and counted by the conversion with no failure (NC8; question
  8). List fields take a comma list or `--add-<field>` and `--remove-<field>` (removing the
  last item removes the field, refused where the field is required) (DOCSM R21).
- Every entry write is one write through the docs pipeline of section 2: one list of record
  writes, one repo version condition, one fingerprint over the doc as the extension prints it
  (R-WRITE; DOCSM R1, R18).

Each container's declaration line gives each field's grammar type and presence from GRAMMAR
section 6; each field's row gives its way of change and acts, an example value, and its ruling
or named choice. The mechanical rows follow 1.1 and cite it. A field is `required`, `optional`,
or `new` (`new` means required on a new entry and absent on a legacy one, GRAMMAR's presence
word).

#### 3.4.1 `responsibilities`

Declaration: name `responsibilities`, parent `doc`, minting given, key
`<repo>/<slug>/responsibilities/<id-renamed>`; field lines with type and presence: `text`
(bare, required), `id` (id, new, never), `original` (block, optional, never); no moves lines; a
`remove: "free"` line; no `kinds` field; mechanical fields after declared fields. The bare
first field's record id is the entry's `id` when present; a legacy keyless entry has a
generated record id drawn by the docs extension's own grammar (R-ORDER; R22; NC5; question 1),
fixed at birth or conversion, and `ctx docs ids` removes the generated-id record and creates
the id-keyed record in one write list (NC5; question 1).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:03:00.000003Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:03:00.000003Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `text` | in place with a trace | `ctx docs entry ... responsibilities <key> --text=<text>`; rewrite | `"Owns the agent-facing corpus discipline as the eighteen docs verbs"` | GRAMMAR field `responsibilities.text` bare; DOCSM R21 |
| `id` | never | the `<slug>-o-<token>` or numbered `o<N>` id at birth, or given by `--id`; `ctx docs ids` on a keyless entry removes the generated-id record and creates the id-keyed record in one write list (NC5; question 1); an id never changes; `responsibilities` declares `remove: "free"`, so a removed record's name is free again at the next version with the removal record given way and older traces kept (RULED26 ruling two) | `"docs-module-o1"` | GRAMMAR field `responsibilities.id` new; DOCSM R22; R-TRACE point 4; NC4; NC5 |

#### 3.4.2 `contract`

Declaration: name `contract`, parent `doc`, minting given, key
`<repo>/<slug>/contract/<id-renamed>`; field lines with type and presence: `rule` (text,
required), `id` (id, new, never), `evidence` (text, required), `detail` (text, optional),
`absence_scope` (list, optional), `original` (block, optional, never); no moves lines; a
`remove: "free"` line; no `kinds` field; mechanical fields after declared fields. A keyless
contract entry has a generated record id drawn by the docs extension's own grammar (R-ORDER;
R22; NC5; question 1), fixed at birth or conversion, and `ctx docs ids` removes the
generated-id record and creates the id-keyed record in one write list (NC5; question 1).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:04:00.000004Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:04:00.000004Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `rule` | in place with a trace | `ctx docs entry ... contract <key> --rule=<text>`; rewrite | `"ctx store is a base builtin beside lane and rhythm (the builtin list, never the reserved list), its grammar verb first"` | GRAMMAR field `contract.rule`; DOCSM R21 |
| `id` | never | the `<slug>-r-<token>` or numbered `r<N>` id at birth, or `--id`; `ctx docs ids` on a keyless entry removes the generated-id record and creates the id-keyed record in one write list (NC5; question 1); an id never changes; `contract` declares `remove: "free"`, so a removed record's name is free again at the next version with the removal record given way and older traces kept (RULED26 ruling two) | `"store-r1"` | GRAMMAR field `contract.id` new; DOCSM R22; R-TRACE point 4; NC4; NC5 |
| `evidence` | in place with a trace | `--evidence=<text>`; rewrite | `"CONTAINERS_DECL"` | GRAMMAR field `contract.evidence`; DOCSM R21 |
| `detail` | in place with a trace | `--detail=<text>` or `--unset=detail`; rewrite | `null` | GRAMMAR field `contract.detail`; DOCSM R21 |
| `absence_scope` | in place with a trace | `--absence-scope=<glob>` or `--add-absence-scope` and `--remove-absence-scope`; rewrite | `[]` | GRAMMAR field `contract.absence_scope`; DOCSM R21 |

#### 3.4.3 `dependencies`

Declaration: name `dependencies`, parent `doc`, minting given, key
`<repo>/<slug>/dependencies/<target-renamed>`; field lines with type and presence: `target`
(word, required, never), `nature` (enum, required, internal or external), `why` (text,
required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds`
field; mechanical fields after declared fields. The record id is the shown `target` through
the renaming rule: `storage core` becomes `storage-core` (R-RENAME; NC11).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:05:00.000005Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:05:00.000005Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `target` | never | the shown target at birth; the record id comes from it; a different target is a new entry and the old removed | `"storage core"` | GRAMMAR field `dependencies.target` key; DOCSM R21; NC4; NC11 |
| `nature` | in place with a trace | `--nature=<internal, external>`; rewrite | `"internal"` | GRAMMAR field `dependencies.nature`; DOCSM R21 |
| `why` | in place with a trace | `--why=<text>`; rewrite | `"Serves the docs namespace through the ctx _data doorway"` | GRAMMAR field `dependencies.why`; DOCSM R21 |

#### 3.4.4 `edges`

Declaration: name `edges`, parent `doc`, minting given, key
`<repo>/<slug>/edges/<direction-key-renamed>`; field lines with type and presence:
`direction` (enum, required, never, exposes or consumes), `via` (enum, required, http,
graphql, amqp, grpc, ftp, ws, events, or streams), `key` (text, required, never), `detail`
(text, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no
`kinds` field; mechanical fields after declared fields. The
composite key is `<direction>:<key>` in today's addressing; the record id is that value
through the renaming rule, the colon and spaces becoming dashes (R-RENAME; R21; NC11).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:06:00.000006Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:06:00.000006Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `direction` | never | the shown direction at birth, part of the record id; a different direction is a new entry and the old removed | `"consumes"` | GRAMMAR field `edges.direction` key part; DOCSM R21; NC4; NC11 |
| `via` | in place with a trace | `--via=<http, graphql, amqp, grpc, ftp, ws, events, streams>`; rewrite | `"streams"` | GRAMMAR field `edges.via`; DOCSM R21 |
| `key` | never | the shown key at birth, part of the record id; a different key is a new entry and the old removed | `"the status-prefixed change delta"` | GRAMMAR field `edges.key` key part; DOCSM R21; NC4; NC11 |
| `detail` | in place with a trace | `--detail=<text>`; rewrite | `"ctx docs check reads a git name-status shaped delta on stdin; active"` | GRAMMAR field `edges.detail`; DOCSM R21 |

#### 3.4.5 `pitfalls`

Declaration: name `pitfalls`, parent `doc`, minting given, key
`<repo>/<slug>/pitfalls/<id-renamed>`; field lines with type and presence: `id` (id,
required, never), `summary` (text, required), `class` (enum, required, bug, tech-debt,
gotcha, or drift-risk), `severity` (enum, required, low, medium, high, or critical), `trigger`
(text, required), `consequence` (text, required), `evidence` (text, required), `original` (block, optional, never); no moves lines; no `remove` line (its id stays retired); no `kinds` field; mechanical
fields after declared fields. The `ctx docs pitfall` verb is the shorthand of `ctx docs entry
... pitfalls`; it draws the id `<slug>-p-<token>` or takes `--id`, and
`--remove --reason=<text>` retires the record with its reason (R22; DOCSM R21; NC15;
R-TEXT).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:07:00.000007Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:07:00.000007Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `id` | never | the `<slug>-p-<token>` or numbered `p<N>` id at birth, or `--id`; an id never changes (R22); `--remove --reason=<text>` removes the record with its reason and its record name is never reused (R-TRACE point 4); today's note that an id is not recycled is policy the verb did not enforce (DOCSM R21) | `"store-p1"` | GRAMMAR field `pitfalls.id`; DOCSM R22, R21; R-TRACE point 4; NC15 |
| `summary` | in place with a trace | `ctx docs pitfall ... --summary=<text>` or `ctx docs entry ... pitfalls <key> --summary=<text>`; rewrite | `"A record copied elsewhere keeps its full address refs, which may later dangle"` | GRAMMAR field `pitfalls.summary`; DOCSM R21 |
| `class` | in place with a trace | `--class=<bug, tech-debt, gotcha, drift-risk>`; rewrite | `"gotcha"` | GRAMMAR field `pitfalls.class`; DOCSM R21 |
| `severity` | in place with a trace | `--severity=<low, medium, high, critical>`; rewrite | `"medium"` | GRAMMAR field `pitfalls.severity`; DOCSM R21 |
| `trigger` | in place with a trace | `--trigger=<text>`; rewrite | `"Copying a store record's text into another container, a doc, or another workspace"` | GRAMMAR field `pitfalls.trigger`; DOCSM R21 |
| `consequence` | in place with a trace | `--consequence=<text>`; rewrite | `"Its ref items still name store# addresses that a later delete or drop leaves dangling"` | GRAMMAR field `pitfalls.consequence`; DOCSM R21 |
| `evidence` | in place with a trace | `--evidence=<text>`; rewrite | `"apply_refs"` | GRAMMAR field `pitfalls.evidence`; DOCSM R21 |

#### 3.4.6 `patterns`

Declaration: name `patterns`, parent `doc`, minting given, key
`<repo>/<slug>/patterns/<name-renamed>`; field lines with type and presence: `name` (text,
required, never), `mechanic` (text, required), `where` (list, required), `gotcha` (text,
optional), `diverges_from_convention` (text, optional), `original` (block, optional, never); no moves
lines; a `remove: "free"` line; no `kinds` field; mechanical fields after declared fields.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:08:00.000008Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:08:00.000008Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `name` | never | the shown name at birth, the record id's source; a different name is a new entry and the old removed | `"single-door codec"` | GRAMMAR field `patterns.name` key; DOCSM R21; NC4; NC11 |
| `mechanic` | in place with a trace | `ctx docs entry ... patterns <key> --mechanic=<text>`; rewrite | `"the corpus codec sits in the corpus layer and the edit, audit, entity, query, and nudge engines stay unchanged"` | GRAMMAR field `patterns.mechanic`; DOCSM R21 |
| `where` | in place with a trace | `--where=<path>` or `--add-where` and `--remove-where`; rewrite | `["extensions/docs-discipline/rust/crates/docs-core/src/corpus.rs"]` | GRAMMAR field `patterns.where`; DOCSM R21 |
| `gotcha` | in place with a trace | `--gotcha=<text>` or `--unset=gotcha`; rewrite | `null` | GRAMMAR field `patterns.gotcha`; DOCSM R21 |
| `diverges_from_convention` | in place with a trace | `--diverges-from-convention=<text>` or `--unset=diverges_from_convention`; rewrite | `null` | GRAMMAR field `patterns.diverges_from_convention`; DOCSM R21 |

#### 3.4.7 `see_also`

Declaration: name `see_also`, parent `doc`, minting given, key
`<repo>/<slug>/see_also/<ref-renamed>`; field lines with type and presence: `ref` (word,
required, never), `why` (text, required), `original` (block, optional, never); no moves lines; a
`remove: "free"` line; no `kinds` field; mechanical fields after declared fields.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:09:00.000009Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:09:00.000009Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `ref` | never | the shown ref at birth, the record id's source; a different ref is a new entry and the old removed | `"extensions"` | GRAMMAR field `see_also.ref` key; DOCSM R21; NC4; NC11 |
| `why` | in place with a trace | `ctx docs entry ... see_also <key> --why=<text>`; rewrite | `"The extension frame that ships this module"` | GRAMMAR field `see_also.why`; DOCSM R21 |

#### 3.4.8 `members`

Declaration: name `members`, parent `doc`, minting given, key
`<repo>/<slug>/members/<name-renamed>`; field lines with type and presence: `name` (word,
required, never), `note` (text, required), `sources` (list, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds` field; mechanical fields
after declared fields. The `members` block is catalog-only (GRAMMAR `#% allows catalog`).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:10:00.000010Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:10:00.000010Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `name` | never | the shown name at birth, the record id's source; a different name is a new entry and the old removed | `"StoreModule"` | GRAMMAR field `members.name` key; DOCSM R21; NC4; NC11 |
| `note` | in place with a trace | `ctx docs entry ... members <key> --note=<text>`; rewrite | `"The free container module over declared containers"` | GRAMMAR field `members.note`; DOCSM R21 |
| `sources` | in place with a trace | `--sources=<path>` or `--add-sources` and `--remove-sources`; rewrite | `["base/.contexture/modules/store/module"]` | GRAMMAR field `members.sources`; DOCSM R21 |

#### 3.4.9 `components`

Declaration: name `components`, parent `doc`, minting given, key
`<repo>/<slug>/components/<name-renamed>`; field lines with type and presence: `name` (text,
required, never), `repo` (word, required), `kind` (word, required), `stack` (text, required),
`responsibilities` (text, required), `sources` (list, optional), `original` (block, optional, never);
no moves lines; a `remove: "free"` line; no `kinds` field; mechanical fields after declared
fields. The record id is the shown `name` through the renaming rule: `store module` becomes
`store-module`, the shown name staying a field (R-DOC; R-RENAME; NC11).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:11:00.000011Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:11:00.000011Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `name` | never | the shown name at birth, the record id's source; a different name is a new entry and the old removed | `"store module"` | GRAMMAR field `components.name` key; R-DOC (the shown name a field); DOCSM R21; NC4; NC11 |
| `repo` | in place with a trace | `ctx docs entry ... components <key> --repo=<word>`; rewrite | `"workspace"` | GRAMMAR field `components.repo`; DOCSM R21 |
| `kind` | in place with a trace | `--kind=<word>`; rewrite | `"builtin module"` | GRAMMAR field `components.kind`; DOCSM R21, R19 |
| `stack` | in place with a trace | `--stack=<text>`; rewrite | `"native Rust in the binary: base/crates/engine/src/store_verbs over the pure core's store modules (store, store_write, store_text, store_decl), the shared loop's turn and landing, and the storage core"` | GRAMMAR field `components.stack`; DOCSM R21 |
| `responsibilities` | in place with a trace | `--responsibilities=<text>`; rewrite | `"The free container module: ctx store get, list, put, set, delete, check, and search over declared containers"` | GRAMMAR field `components.responsibilities`; DOCSM R21 |
| `sources` | in place with a trace | `--sources=<glob>` or `--add-sources` and `--remove-sources`; rewrite | `["base/.contexture/modules/store/**"]` | GRAMMAR field `components.sources`; DOCSM R21 |

#### 3.4.10 `layers`

Declaration: name `layers`, parent `doc`, minting given, key
`<repo>/<slug>/layers/<name-renamed>`; field lines with type and presence: `name` (text,
required, never), `order` (int, required), `responsibilities` (text, required),
`allowed_dependencies` (list, required), `path_patterns` (list, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds` field; mechanical fields
after declared fields.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:12:00.000012Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:12:00.000012Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `name` | never | the shown name at birth, the record id's source; a different name is a new entry and the old removed | `"engine"` | GRAMMAR field `layers.name` key; DOCSM R21; NC4; NC11 |
| `order` | in place with a trace | `ctx docs entry ... layers <key> --order=<number>`; rewrite | `1` | GRAMMAR field `layers.order` int; DOCSM R21 |
| `responsibilities` | in place with a trace | `--responsibilities=<text>`; rewrite | `"the command line"` | GRAMMAR field `layers.responsibilities`; DOCSM R21 |
| `allowed_dependencies` | in place with a trace | `--allowed-dependencies=<name>` or `--add-allowed-dependencies` and `--remove-allowed-dependencies`; rewrite | `[]` | GRAMMAR field `layers.allowed_dependencies`; DOCSM R21 |
| `path_patterns` | in place with a trace | `--path-patterns=<glob>` or `--add-path-patterns` and `--remove-path-patterns`; rewrite | `["base/crates/engine/**"]` | GRAMMAR field `layers.path_patterns`; DOCSM R21 |

#### 3.4.11 `stages`

Declaration: name `stages`, parent `doc`, minting given, key
`<repo>/<slug>/stages/<stage-renamed>`; field lines with type and presence: `stage` (text,
required, never), `order` (int, required), `description` (text, required), `evidence` (text,
required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds`
field; mechanical fields after declared fields.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:13:00.000013Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:13:00.000013Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `stage` | never | the shown stage at birth, the record id's source; a different stage is a new entry and the old removed | `"build"` | GRAMMAR field `stages.stage` key; DOCSM R21; NC4; NC11 |
| `order` | in place with a trace | `ctx docs entry ... stages <key> --order=<number>`; rewrite | `1` | GRAMMAR field `stages.order` int; DOCSM R21 |
| `description` | in place with a trace | `--description=<text>`; rewrite | `"compile and place the binary"` | GRAMMAR field `stages.description`; DOCSM R21 |
| `evidence` | in place with a trace | `--evidence=<text>`; rewrite | `"engine::init"` | GRAMMAR field `stages.evidence`; DOCSM R21 |

#### 3.4.12 `deployables`

Declaration: name `deployables`, parent `doc`, minting given, key
`<repo>/<slug>/deployables/<name-renamed>`; field lines with type and presence: `name` (text,
required, never), `type` (text, required), `runtime` (text, required), `entrypoint` (text,
required), `evidence` (text, required), `detail` (text, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds` field; mechanical fields
after declared fields. The block is architecture-only (GRAMMAR `#% allows architecture`).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:14:00.000014Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:14:00.000014Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `name` | never | the shown name at birth, the record id's source; a different name is a new entry and the old removed | `"ctx binary"` | GRAMMAR field `deployables.name` key; DOCSM R21; NC4; NC11 |
| `type` | in place with a trace | `ctx docs entry ... deployables <key> --type=<text>`; rewrite | `"Worker Service"` | GRAMMAR field `deployables.type`; DOCSM R21 |
| `runtime` | in place with a trace | `--runtime=<text>`; rewrite | `"native Rust"` | GRAMMAR field `deployables.runtime`; DOCSM R21 |
| `entrypoint` | in place with a trace | `--entrypoint=<text>`; rewrite | `"base/crates/ctx/src/main.rs"` | GRAMMAR field `deployables.entrypoint`; DOCSM R21 |
| `evidence` | in place with a trace | `--evidence=<text>`; rewrite | `"engine::ctx::main"` | GRAMMAR field `deployables.evidence`; DOCSM R21 |
| `detail` | in place with a trace | `--detail=<text>`; rewrite | `"installed once per machine on the PATH"` | GRAMMAR field `deployables.detail`; DOCSM R21 |

#### 3.4.13 `data_flow`

Declaration: name `data_flow`, parent `doc`, minting given, key
`<repo>/<slug>/data_flow/<from-to-renamed>`; field lines with type and presence: `from`
(text, required, never), `to` (text, required, never), `evidence` (text, required), `detail`
(text, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no
`kinds` field; mechanical fields after declared fields. The composite key is `<from>><to>` in
today's addressing; the record id is that value through the renaming rule, spaces and `>`
becoming dashes (R-RENAME; R21; NC11).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:15:00.000015Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:15:00.000015Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `from` | never | the shown source at birth, part of the record id; a different from is a new entry and the old removed | `"ctx engine"` | GRAMMAR field `data_flow.from` key part; DOCSM R21; NC4; NC11 |
| `to` | never | the shown destination at birth, part of the record id; a different to is a new entry and the old removed | `"storage core"` | GRAMMAR field `data_flow.to` key part; DOCSM R21; NC4; NC11 |
| `evidence` | in place with a trace | `ctx docs entry ... data_flow <key> --evidence=<text>`; rewrite | `"ctx _data"` | GRAMMAR field `data_flow.evidence`; DOCSM R21 |
| `detail` | in place with a trace | `--detail=<text>`; rewrite | `"commands reach storage through the doorway"` | GRAMMAR field `data_flow.detail`; DOCSM R21 |

#### 3.4.14 `dependency_rules`

Declaration: name `dependency_rules`, parent `doc`, minting given, key
`<repo>/<slug>/dependency_rules/<id-renamed>`; field lines with type and presence: `rule`
(text, required), `evidence` (text, required), `detail` (text, required), `original` (block, optional, never); no moves lines; a
`remove: "free"` line; no `kinds` field; mechanical fields after declared fields. GRAMMAR
gives this block `key=none`; each entry's record id is a generated id drawn by the docs
extension's own grammar (R-ORDER; R22's `<slug>-<letter>-<token>`, numbered forms, never
recycled), fixed at birth or conversion and never renumbered or changed, and the entry is
addressed by that generated id (`docs#<repo>/<slug>/dependency_rules/<id>`). The address by
place `#<N>` of today's verb leaves the entry verb as an intended change (R-ORDER; W9; R21;
NC5; question 1).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:16:00.000016Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:16:00.000016Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `rule` | in place with a trace | `ctx docs entry ... dependency_rules <generated-id> --rule=<text>`; rewrite | `"The engine depends on no module to dispatch one; every module is discovered from the filesystem and assemblies never run module code."` | GRAMMAR field `dependency_rules.rule`; R-ORDER; DOCSM R21 |
| `evidence` | in place with a trace | `--evidence=<text>`; rewrite | `"module_dir"` | GRAMMAR field `dependency_rules.evidence`; DOCSM R21 |
| `detail` | in place with a trace | `--detail=<text>`; rewrite | `"The runtime is one machine binary installed once per machine on the PATH"` | GRAMMAR field `dependency_rules.detail`; DOCSM R21 |

#### 3.4.15 `run`, `build`, `test`, `debug`, and `observability`

Five containers share one grammar shape (GRAMMAR's `#% field run|build|test|debug|observability`
lines): parent `doc`, minting given, key `<repo>/<slug>/<block>/<step-renamed>`; field lines
with type and presence: `step` (text, required, never), `evidence` (text, required), `detail`
(text, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no
`kinds` field; mechanical fields after declared fields. Their declarations differ in name and
key word (`run`, `build`, `test`, `debug`, `observability`); each renders its block's
entries, and `debug` and `observability` are operational-only blocks (GRAMMAR `#% allows
operational`). The shown `step` is the record id's source through the renaming rule:
`Install an extension from a catalog` becomes `Install-an-extension-from-a-catalog`, the
shown step staying a field (R-DOC; R-RENAME; NC11).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:17:00.000017Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:17:00.000017Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `step` | never | the shown step at birth, the record id's source; a different step is a new entry and the old removed | `"Install an extension from a catalog"` | GRAMMAR field `step` of the five blocks (first field, key); R-DOC (the shown name a field); DOCSM R21; NC4; NC11 |
| `evidence` | in place with a trace | `ctx docs entry ... <block> <key> --evidence=<text>`; rewrite | `"PACKAGE_INSTALL; host_ok; programs_ok; feature_probe; binaries; auto_name; containers_plan; local_view; store.cond"` | GRAMMAR field `evidence` of the five blocks; DOCSM R21 |
| `detail` | in place with a trace | `--detail=<text>`; rewrite | `"On the human's explicit go at the act, run ctx extension install <extension>"` | GRAMMAR field `detail` of the five blocks; DOCSM R21 |

#### 3.4.16 `areas`

Declaration: name `areas`, parent `doc`, minting given, key
`<repo>/<slug>/areas/<area-renamed>`; field lines with type and presence: `area` (text,
required, never), `axis` (enum, required, mechanism or capability), `overview` (text,
required), `points_to` (word, required), `original` (block, optional, never); no moves lines; a
`remove: "free"` line; no `kinds` field; mechanical fields after declared fields. The block
is overview-only (GRAMMAR `#% allows overview`).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:18:00.000018Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:18:00.000018Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `area` | never | the shown area at birth, the record id's source; a different area is a new entry and the old removed | `"runtime"` | GRAMMAR field `areas.area` key; DOCSM R21; NC4; NC11 |
| `axis` | in place with a trace | `ctx docs entry ... areas <key> --axis=<mechanism, capability>`; rewrite | `"mechanism"` | GRAMMAR field `areas.axis`; DOCSM R21 |
| `overview` | in place with a trace | `--overview=<text>`; rewrite | `"how the binary runs"` | GRAMMAR field `areas.overview`; DOCSM R21 |
| `points_to` | in place with a trace | `--points-to=<doc-slug>`; rewrite | `"the-engine"` | GRAMMAR field `areas.points_to`; DOCSM R21 |

#### 3.4.17 `caveats`

Declaration: name `caveats`, parent `doc`, minting given, key
`<repo>/<slug>/caveats/<id-renamed>`; field lines with type and presence: `id` (id, required,
never), `text` (text, required), `original` (block, optional, never); no moves lines; a
`remove: "free"` line; no `kinds` field; mechanical fields after declared fields. The block
is overview-only (GRAMMAR `#% allows overview`).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T09:19:00.000019Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:19:00.000019Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place | `1` | 1.1 |
| `id` | never | the `<slug>-c-<token>` or numbered `c<N>` id at birth, or `--id`; an id never changes | `"demo-c1"` | GRAMMAR field `caveats.id`; DOCSM R22; R21 |
| `text` | in place with a trace | `ctx docs entry ... caveats <key> --text=<text>`; rewrite | `"the corpus is untracked by default"` | GRAMMAR field `caveats.text`; DOCSM R21 |

### 3.5 `repo_version`

Declaration: name `repo_version`, parent none (`parent: ""`), minting given, key
`repo_version/<repo>/version`; field lines with type and presence: `repo` (word, required,
never), `version` (int, required), `original` (block, optional, never); no moves lines; a `remove: "free"` line; no `kinds`
field; mechanical fields after declared fields. One record per repo whose docs are written,
the one guard of part 8: every docs write conditions its one list of record writes on this
record's `_version` and raises `version` and `_version` by one in the same list; a write that
changes nothing writes nothing (R-WRITE; DOCSM R18; NC7; NC10; NC13). Conversion creates one
for each repo holding docs at `version: 1` and `_version: 1`; a repo's first docs write with
no record creates it create-only with `if-version=absent` at the same two values, `_born`
equal to `_changed` (NC7; question 5). The shared logic guarantees `version` equals `_version`
on every write and refuses a write where they differ; every changing docs write leaves one
trace on this record (`_trace/repo_version/<repo>/version/<version-replaced>`). The example
below shows the record after one docs write has raised it from 1 to 2.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write; omitted when migrated unknown (view null) | `"2026-12-25T08:00:00.000000Z"` | 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:30:00.000020Z"` | 1.1 |
| `_change` | only by its own acts (every write) | `changed`, `wrong`, or `not_said` | `"not_said"` | 1.1 |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each docs write to the repo that changes something; the condition the list names | `2` | R-WRITE (a write conditioned on that one version); 1.1; NC7 |
| `repo` | never | the shown repo at birth; the key's own field | `"workspace"` | R-WRITE; NC7 |
| `version` | in place with a trace | raised by one in the same write list as every docs write to the repo that changes something; never raised by a no-change write; the shared logic keeps it equal to `_version` | `2` | R-WRITE (its version raised by every docs write to that repo); NC7; NC10 |

The key shape `repo_version/<repo>/version` has three segments and so is disjoint from a doc
key (`<repo>/<slug>`, two segments) and a piece key (`<repo>/<slug>/<container>/<id>`, four
or more), and its first segment is a fixed word. The exact data-file key line and the
declaration grammar that admits several container key shapes are table 3's and step three's;
NC13 and question 10 carry the choice.

## 4. The addresses kept on every surface, and the record-name mapping

Ruling: R-DOC says the docs keep their own addresses on every surface, the docs extension
turning an address into a record name in its own code, names with spaces or a two-part id
passing the one renaming rule, a space or a slash becoming a dash, the shown name staying a
field and the old address still finding the record. R-NAME and R-RENAME give the rule: every
refused character becomes a dash; a leading dash or underscore becomes `x`; the namespace
suffix `.md` the docs data file declares is stripped repeatedly from every record-name segment
so no segment ever ends with it, because a record's trace key `_trace/<record-name>/<version>`
makes every segment interior and ctx-core's reserved key rule refuses an interior segment
ending with the suffix (`ctx_core::store_rule::key::key_admits_for`);
the strip runs after byte mapping and the leading fix and before the trailing-dot clause (so
`foo..md` becomes `foo-`, never a trailing dot), the Windows reserved-base clause, and the
caps; a trailing dot becomes a dash; a Windows reserved base gets a trailing dash; a segment is
capped at 200 bytes and a record name at 484 bytes shortened as prefix, dash, and the first 12
hex digits of sha256 of the raw segment; a name already taken, a double or a case twin, takes
the lowest free counter after it, the first keeping the plain name, and the counter is appended
after the strip and never restores the suffix; no pointer is rewritten anywhere; whenever anyone
asks for a name storage would refuse, ctx applies the same rule first; A35RO G widens the rule
to a leading dash or underscore, a trailing dot, and a Windows reserved name, and caps a name so
its trace's key fits. Stored ref and key fields keep the shown text as written, including a
`.md` a ref ends with; only the record name and the trace key built from it drop the suffix.

### 4.1 The surfaced addresses

| entity | address today on every surface | example | record name |
| --- | --- | --- | --- |
| doc | `docs#<repo>/<slug>`; CLI `docs/<repo>/<slug>.md` or `<repo> <slug>` | `docs#workspace/operations`; `docs/workspace/operations.md` | `<repo>/<slug>` in container `doc` |
| header entity | reserved key `header`: `ctx docs get <repo>/<slug>/header` | `ctx docs get workspace/operations/header` | rendered in grammar block order from the doc record's header fields and its `member_source`, `rule`, and entry records, entries by name; no stored header container, and no comment or blank line is stored (NC14; question 7) |
| rule | `docs#<repo>/<slug>/rule/<category>/<rule-slug>` | `docs#workspace/conventions/rule/rust/tests` | `<repo>/<slug>/rule/<id-renamed>` in `rule`; `rust/tests` becomes `rust-tests` |
| id-keyed entry (contract rule, responsibility, pitfall, caveat) | `docs#<repo>/<slug>/<id>` | `docs#workspace/store/store-p1`; `docs#workspace/docs-module/docs-module-o1` | `<repo>/<slug>/<block>/<id-renamed>`: `store-p1` -> `pitfalls/store-p1`, `docs-module-o1` -> `responsibilities/docs-module-o1`, `store-r1` -> `contract/store-r1`, a caveat -> `caveats/<id>` |
| other keyed entry | `docs#<repo>/<slug>/<block>/<key>` where key is the first field's value, `<from>><to>` for data_flow, `<direction>:<key>` for edges, encoded as one token on a search row or get key | `docs#workspace/operations/run/Install an extension from a catalog`; search row `.../run/Install%20an%20extension%20from%20a%20catalog`; `docs#workspace/system-map/components/store%20module` | `<repo>/<slug>/<block>/<key-renamed>`: `run/Install-an-extension-from-a-catalog`; `components/store-module`; `edges/consumes-the-status-prefixed-change-delta` |
| keyless or legacy entry | `docs#<repo>/<slug>/<block>/<id>` where the id is the generated record id drawn by the docs extension's own grammar (R-ORDER; R22; NC5; question 1); the entry verb's key is that generated id, and the address by place `#N` leaves the verb as an intended change (W9); no get key today (owned by the header entity) | `docs#workspace/system-map/dependency_rules/system-map-d-k7m2q`; `ctx docs entry workspace system-map dependency_rules system-map-d-k7m2q` | `<repo>/<slug>/<block>/<id-renamed>`: `workspace/system-map/dependency_rules/system-map-d-k7m2q` (generated id illustrative) |
| block (section) | prose section address `#<block>` in-doc or `<slug>.md#<block>` across docs, per the section-refs law; no `docs#` get key today; a list block's marker line and a `rule` block have no block record of their own (a list block prints from its entry records; a `rule` block's records are the individual `rule` records) | `operations.md#run`; `#contract` | no record for a list block or a `rule` block; a `member_source` block -> `<repo>/<slug>/member_source/member_source` in `member_source` |
| repo version | no docs surface address | none | `repo_version/<repo>/version` in `repo_version` |

The `ctx docs get` key encoding stays ENTITY's: every ASCII byte outside letters, digits, and
`- _ . / : , + @` is written `%XX` in uppercase hex (a blank `%20`, an apostrophe `%27`, `%`
`%25`, `>` `%3E`), every other byte kept; a key with no percent sign also answers its
one-token old spelling, and a search row's id is that encoded key (R-98mvk). The extension
turns the asked address into the record name by applying the renaming rule to its key part;
the encoding is a surface spelling only and never enters the record name.

### 4.2 The mapping in examples

- A doc: `docs#workspace/operations` -> `workspace/operations` in `doc`. The doc record holds
  the header fields; the extension fetches `doc` first and its piece records from their
  containers, printing blocks in grammar order and entries by name (1.2; R-ORDER).
- A header: `docs#workspace/operations/header` -> no stored header container. The header
  entity renders the `@doc` line and the doc record's header fields, then each block in
  grammar order from its `member_source`, `rule`, and entry records, entries by name; no
  comment or blank line is stored (ENTITY `header()`; DOCSM r-98mvk; R-DOC: the header is
  fields of the doc record; R-ORDER; ENTITY's reserved key `header` stays the surface key)
  (NC14; question 7).
- A two-part id: the rule `rust/tests` in `workspace/conventions` has shown `id`
  `"rust/tests"`; the slash is a refused character, becomes a dash, and the record name is
  `workspace/conventions/rule/rust-tests` in container `rule`. The old address
  `docs#workspace/conventions/rule/rust/tests` finds it because the extension applies the
  same rule to the asked id (R-DOC; R-RENAME).
- A space: the run step `Install an extension from a catalog` in `workspace/operations` has
  shown `step` `"Install an extension from a catalog"`; the spaces become dashes and the
  record name is `workspace/operations/run/Install-an-extension-from-a-catalog`. The old
  address `docs#workspace/operations/run/Install an extension from a catalog`, and its
  encoded surface `.../run/Install%20an%20extension%20from%20a%20catalog`, both find it.
- Another space: the component `store module` in `workspace/system-map` has shown `name`
  `"store module"`; the record name is `workspace/system-map/components/store-module`; the
  old address `docs#workspace/system-map/components/store%20module` finds it (the encoded
  key example of R-98mvk and ENTITY).
- A composite key: the edge direction `consumes`, key `the status-prefixed change delta` in
  `workspace/docs-module` has today's key `edges/consumes:the status-prefixed change delta`;
  the colon and spaces become dashes and the record name is
  `workspace/docs-module/edges/consumes-the-status-prefixed-change-delta`; the old address
  `docs#workspace/docs-module/edges/consumes:the%20status-prefixed%20change%20delta` finds it.
- An apostrophe and a space: the test step `Run an extension's tests` in `workspace/operations`
  has shown `step` `"Run an extension's tests"`; the apostrophe and spaces become dashes and
  the record name is `workspace/operations/test/Run-an-extension-s-tests`.
- A suffix: the `@see_also` ref `docs/testing.md` in `workspace/testing` keeps its shown `ref`
  `docs/testing.md`; the slash becomes a dash and the trailing `.md` is stripped, so the record
  name is `workspace/testing/see_also/docs-testing` and its trace key
  `_trace/workspace/testing/see_also/docs-testing/1` is admitted; `tests/README.md` maps the
  same way to `workspace/testing/see_also/tests-README` (4.1; R-RENAME; `address::normalize_segment`,
  `address::entry_record_name`). The old address
  `docs#workspace/testing/see_also/docs/testing.md`, its bare form
  `workspace/testing/see_also/docs/testing.md`, and its percent-encoded form
  `docs#workspace/testing/see_also/docs%2Ftesting.md` resolve to that record by its shown `ref`
  field (`ctx docs get wtest/unit/see_also/docs/testing.md` reads it); its normalized form
  `docs#workspace/testing/see_also/docs-testing.md` resolves through the normalized-form match
  when no shown key matches exactly and a sole candidate holds it, and the normalizer gives the
  same stripped name for the old address and its normalized form
  (`address::normalize_old_address`; `corpus::resolve_old_in_docs`). A record migrated before
  this clause keeps its old `.md`-suffixed name and still reads through its shown `ref` field,
  while its old trace key stays refused by ctx-core's key rule; the live migration runs with
  the clause and the dry run refuses a planned old name rather than passing (4.3; 2.1 W3).
- A keyless entry: an entry under `@dependency_rules` of `workspace/system-map` has a
  generated id as its record name, for example
  `workspace/system-map/dependency_rules/system-map-d-k7m2q` in `dependency_rules`, drawn at
  conversion and never changed (the token illustrative); its address is that generated id,
  and the entry verb takes the generated id as its key. Inserting another entry leaves every
  entry record untouched and no order is stored; no `#` enters a key, and the address by place
  `#N` leaves the verb (R-ORDER; W9; R22; NC5; question 1).
- An id-keyed entry: the pitfall `store-p1` of `workspace/store` has today's address
  `docs#workspace/store/store-p1`; the record name is
  `workspace/store/pitfalls/store-p1`, the container word `pitfalls` sitting only in the
  record name while the surface address stays today's (R-DOC: the addresses stay, the
  extension maps).
- A block section: `operations.md#run` is the section address; `#run` in-doc and
  `<slug>.md#run` across docs keep answering as the section-refs law's logical addresses. A
  list block's marker line has no record of its own: its entries are the records in the
  block's container, and the block prints at its grammar order from them; a `rule` block's
  records are its individual `rule` records, and a `member_source` block maps to
  `<repo>/<slug>/member_source/member_source` in `member_source` (R-ORDER).
- A renamed name's shown name: every record keeps the shown value in its field (`id` for a
  rule or an id-keyed entry, `step`, `name`, `target`, `ref`, `stage`, `area`, `from`/`to`,
  `direction`/`key`) and the old address finds the record through the extension's normalizer;
  when a renamed name collides, the lowest free counter suffixes the record name and the dry
  run lists the rename (R-RENAME). The first, plain-named record keeps its plain name; the
  docs extension resolves an old entry address by the entry's shown key field read with the
  repo, so a colliding old address reaches the entry whose shown key it names and never
  answers with another record; a missing entry refuses not found (MCHECK answer thirteen;
  MC2 98a938ab). An existing doc whose repo or slug the widened key rule refuses
  keeps its shown fields and takes the renamed record name through the same rule, its old
  address resolving through the normalizer (NC20; question 17). In today's corpus the
  conversion lists every piece name holding a space, a slash, a colon, an apostrophe, a `>`,
  or another character the key rule refuses as renamed.

### 4.3 What the record name is not

A record's name is its stored identity and never changes: a corrected shown value in a key
field is refused rather than renaming the record, and a changed key is a new entry created
and the old removed in one write list (NC4; question 3; CORR (19)). A removed record leaves
its address answering removed and why; on the 24 free containers the name may be written
again at the next version with the removal record given way and older traces kept, while a
pitfall's id stays retired (RULED26 ruling two); an uninstall that deletes removes the
module's whole namespace and frees its names (A35RO G).
Pointers in details, ideas, the corpus, guides, and other units are never rewritten, because
the old logical address still resolves through the same rule (R-RENAME); an old entry
address is resolved by the entry's shown key field read with the repo, so after a collision
it reaches the entry whose shown key it names and never another record (MCHECK answer
thirteen; MC2 98a938ab). A removed entry of a free container leaves its address answering
removed and why and its name may be written again; a pitfall's id stays retired (RULED26
ruling two).

The record-name rule keeps every segment free of the namespace suffix, so every trace key
`_trace/<record-name>/<version>` and removal key `_trace/<record-name>/removed` the docs
extension plans is admitted on ctx-core's reserved key path (`ctx_core::store_rule::key::key_admits_for`
with the docs facts and reserved true; `address::name_ok`). A planned name that breaks the rule,
an old `.md`-suffixed name read from a pre-clause migrated corpus included, refuses the dry run
rc 1 naming the record before anything is written, and the real write refuses alike
(`write::check_planned_names`; 2.1 W3).

## 5. Stored example records

One record for every container (25 containers, one example each), plus the one declaration
record in 5.26: 26 JSON examples in all. Every JSON block is the table 1 JSON-like view over the
record's values: numbers, booleans, and null render native and a list field renders as an
array, while the stored bytes are table 3 section 2.1's record grammar with the mechanical fields
of section 2.2, absent optional fields omitted and the mechanical fields after the declared
fields; the record name is printed above each example, and the JSON blocks are the view, not
stored bytes (MASTER). Values are illustrative shapes from GRAMMAR and today's corpus;
an example invented for a container with no live instance is marked `illustrative` with its
doc kind in its heading, and its evidence strings are illustrative shapes unless a real
greppable symbol is named. Long values are shortened with `...` as exact prefixes; the
mechanical fields carry real shapes, and a migrated record omits an unknown birth or change
time from its stored bytes (null in the view alone), with `_change: "not_said"` and
`_version: 1` (MCHECK answer twelve) (1.1; NC9).

### 5.1 `doc`: `workspace/operations`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "kind": "operational",
  "slug": "operations",
  "repo": "workspace",
  "role": null,
  "description": "The workspace operations: the runtime, the native build, the machine installer and ctx init, the drawer lookup, ctx migrate, the payload apply, the fleet sync, the test pipeline, and the close gate",
  "sources": ["tests/**", ".contexture/extensions/modules/docs/scripts/gate", "install.sh", "base/.contexture/ONBOARDING.md", "base/Cargo.toml", "base/Cargo.lock", ".github/workflows/**", "rust-toolchain.toml", "base/crates/engine/src/package/**", "docs/extensions.md", "base/crates/engine/src/init.rs", "base/crates/engine/src/init/payload.rs", "base/crates/engine/src/migrate.rs", "base/crates/engine/src/lf.rs", "base/crates/storage/src/drawer.rs", "base/crates/engine/src/ctx.rs", "base/crates/engine/src/hooks.rs", "install.ps1"],
  "keywords": ["run", "build", "test", "gate", "apply", "sync", "fleet", "pipeline", "suites", "vitest", "native", "cargo"],
  "upstream": null,
  "parent": null,
  "children": []
}
```

### 5.2 `member_source`: `workspace/family-catalog/member_source/member_source` (illustrative; doc kind catalog)

```json
{
  "_born": "2026-12-25T09:00:05.000005Z",
  "_changed": "2026-12-25T09:00:05.000005Z",
  "_change": "not_said",
  "_version": 1,
  "pattern": "^([A-Za-z0-9_-]+)$",
  "sources": ["base/.contexture/modules/**"]
}
```

### 5.3 `rule`: `workspace/conventions/rule/git-conventional-commits`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "id": "git/conventional-commits",
  "directive": "must",
  "statement": "Use Conventional Commits (type(scope): description) for every commit message.",
  "status": "followed",
  "prevalence": "universal",
  "layer": "workspace",
  "provenance": "ratified",
  "scope": "All workspace and repository commit messages.",
  "exception": null,
  "caution": null,
  "enforced_at": [],
  "evidence": "git log --oneline",
  "anti": "updated files and fixed bug",
  "good": "fix(auth): handle expired token in refresh flow"
}
```

### 5.4 `responsibilities`: `workspace/docs-module/responsibilities/docs-module-o1`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "text": "Owns the agent-facing corpus discipline as the eighteen docs verbs ...",
  "id": "docs-module-o1"
}
```

### 5.5 `contract`: `workspace/store/contract/store-r1`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "rule": "ctx store is a base builtin beside lane and rhythm (the builtin list, never the reserved list) ...",
  "id": "store-r1",
  "evidence": "CONTAINERS_DECL",
  "detail": null,
  "absence_scope": []
}
```

### 5.6 `dependencies`: `workspace/docs-module/dependencies/storage-core`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "target": "storage core",
  "nature": "internal",
  "why": "Serves the docs namespace (key <repo>/<slug>) through the ctx _data doorway the engine answers before discovery: ..."
}
```

### 5.7 `edges`: `workspace/docs-module/edges/consumes-the-status-prefixed-change-delta`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "direction": "consumes",
  "via": "streams",
  "key": "the status-prefixed change delta",
  "detail": "ctx docs check reads a git name-status shaped delta on stdin ...; active"
}
```

### 5.8 `pitfalls`: `workspace/store/pitfalls/store-p1`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "id": "store-p1",
  "summary": "A record copied elsewhere keeps its full address refs, which may later dangle",
  "class": "gotcha",
  "severity": "medium",
  "trigger": "Copying a store record's text into another container, a doc, or another workspace",
  "consequence": "Its ref items still name store# addresses that a later delete or drop leaves dangling; ...",
  "evidence": "apply_refs"
}
```

### 5.9 `patterns`: `workspace/the-engine/patterns/single-door-codec` (illustrative; doc kind structural)

```json
{
  "_born": "2026-12-25T09:08:00.000008Z",
  "_changed": "2026-12-25T09:08:00.000008Z",
  "_change": "not_said",
  "_version": 1,
  "name": "single-door codec",
  "mechanic": "the corpus codec sits in the corpus layer and the edit, audit, entity, query, and nudge engines stay unchanged",
  "where": ["extensions/docs-discipline/rust/crates/docs-core/src/corpus.rs"],
  "gotcha": null,
  "diverges_from_convention": null
}
```

### 5.10 `see_also`: `workspace/docs-module/see_also/extensions`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "ref": "extensions",
  "why": "The extension frame that ships this module: its mirror and reference material (plugins-r1) ..."
}
```

### 5.11 `members`: `workspace/family-catalog/members/StoreModule` (illustrative; doc kind catalog)

```json
{
  "_born": "2026-12-25T09:10:00.000010Z",
  "_changed": "2026-12-25T09:10:00.000010Z",
  "_change": "not_said",
  "_version": 1,
  "name": "StoreModule",
  "note": "The free container module over declared containers",
  "sources": ["base/.contexture/modules/store/module"]
}
```

### 5.12 `components`: `workspace/system-map/components/store-module`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "name": "store module",
  "repo": "workspace",
  "kind": "builtin module",
  "stack": "native Rust in the binary: base/crates/engine/src/store_verbs over the pure core's store modules (store, store_write, store_text, store_decl), the shared loop's turn and landing, and the storage core",
  "responsibilities": "The free container module, a base builtin beside lane and rhythm: ctx store get, list, put, set, delete, check, and search, verb first over containers declared as records of its builtin containers container (a description, a minting, and field lines), each answered in process through the pure core and the shared loop, the reads ...",
  "sources": ["base/.contexture/modules/store/**"]
}
```

### 5.13 `layers`: `workspace/system-map/layers/engine` (illustrative; doc kind architecture)

```json
{
  "_born": "2026-12-25T09:12:00.000012Z",
  "_changed": "2026-12-25T09:12:00.000012Z",
  "_change": "not_said",
  "_version": 1,
  "name": "engine",
  "order": 1,
  "responsibilities": "the command line",
  "allowed_dependencies": [],
  "path_patterns": ["base/crates/engine/**"]
}
```

### 5.14 `stages`: `workspace/system-map/stages/build` (illustrative; doc kind architecture)

```json
{
  "_born": "2026-12-25T09:13:00.000013Z",
  "_changed": "2026-12-25T09:13:00.000013Z",
  "_change": "not_said",
  "_version": 1,
  "stage": "build",
  "order": 1,
  "description": "compile and place the binary",
  "evidence": "engine::init"
}
```

### 5.15 `deployables`: `workspace/system-map/deployables/ctx-binary` (illustrative; doc kind architecture)

```json
{
  "_born": "2026-12-25T09:14:00.000014Z",
  "_changed": "2026-12-25T09:14:00.000014Z",
  "_change": "not_said",
  "_version": 1,
  "name": "ctx binary",
  "type": "Worker Service",
  "runtime": "native Rust",
  "entrypoint": "base/crates/ctx/src/main.rs",
  "evidence": "engine::ctx::main",
  "detail": "installed once per machine on the PATH"
}
```

### 5.16 `data_flow`: `workspace/system-map/data_flow/ctx-engine-storage-core` (illustrative; doc kind architecture)

```json
{
  "_born": "2026-12-25T09:15:00.000015Z",
  "_changed": "2026-12-25T09:15:00.000015Z",
  "_change": "not_said",
  "_version": 1,
  "from": "ctx engine",
  "to": "storage core",
  "evidence": "ctx _data",
  "detail": "commands reach storage through the doorway"
}
```

### 5.17 `dependency_rules`: `workspace/system-map/dependency_rules/system-map-d-k7m2q` (converted live entry; the generated record id is illustrative)

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "rule": "The engine depends on no module to dispatch one; every module is discovered from the filesystem and assemblies never run module code.",
  "evidence": "module_dir",
  "detail": "The runtime is one machine binary installed once per machine on the PATH ..."
}
```

### 5.18 `run`: `workspace/operations/run/Install-an-extension-from-a-catalog`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "step": "Install an extension from a catalog",
  "evidence": "PACKAGE_INSTALL; host_ok; programs_ok; feature_probe; binaries; auto_name; containers_plan; local_view; store.cond",
  "detail": "On the human's explicit go at the act, run ctx extension install <extension> ..."
}
```

### 5.19 `build`: `workspace/operations/build/Ship-the-release`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "step": "Ship the release",
  "evidence": "AGENTS.workspace.md",
  "detail": "The engine and the storage core compile: the release gate's global setup builds the native ctx ..."
}
```

### 5.20 `test`: `workspace/operations/test/Run-the-upstream-test-pipeline`

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "step": "Run the upstream test pipeline",
  "evidence": "tests/package.json",
  "detail": "The tests are TypeScript vitest projects whose global setup first builds the native ctx ..."
}
```

### 5.21 `debug`: `workspace/operations/debug/Attach-the-profiler` (illustrative; doc kind operational)

```json
{
  "_born": "2026-12-25T09:17:00.000017Z",
  "_changed": "2026-12-25T09:17:00.000017Z",
  "_change": "not_said",
  "_version": 1,
  "step": "Attach the profiler",
  "evidence": "engine::debug",
  "detail": "launch the binary under the profiler"
}
```

### 5.22 `observability`: `workspace/operations/observability/Read-the-health-line` (illustrative; doc kind operational)

```json
{
  "_born": "2026-12-25T09:17:30.000018Z",
  "_changed": "2026-12-25T09:17:30.000018Z",
  "_change": "not_said",
  "_version": 1,
  "step": "Read the health line",
  "evidence": "ctx_core::store_rule::health::health_verdict",
  "detail": "ctx unit diagnose prints the storage health"
}
```

### 5.23 `areas`: `workspace/demo/areas/runtime` (illustrative; doc kind overview, workspace/demo)

```json
{
  "_born": "2026-12-25T09:18:00.000018Z",
  "_changed": "2026-12-25T09:18:00.000018Z",
  "_change": "not_said",
  "_version": 1,
  "area": "runtime",
  "axis": "mechanism",
  "overview": "how the binary runs",
  "points_to": "the-engine"
}
```

### 5.24 `caveats`: `workspace/demo/caveats/demo-c1` (illustrative; doc kind overview, workspace/demo)

```json
{
  "_born": "2026-12-25T09:19:00.000019Z",
  "_changed": "2026-12-25T09:19:00.000019Z",
  "_change": "not_said",
  "_version": 1,
  "id": "demo-c1",
  "text": "the corpus is untracked by default"
}
```

### 5.25 `repo_version`: `repo_version/workspace/version` (after one docs write raised it from 1 to 2)

```json
{
  "_born": "2026-12-25T08:00:00.000000Z",
  "_changed": "2026-12-25T09:30:00.000020Z",
  "_change": "not_said",
  "_version": 2,
  "repo": "workspace",
  "version": 2
}
```

### 5.26 One example declaration record: the `doc` container

One declaration record for the `doc` container, shown in the table 1 section 4 JSON-like view
over table 3's declaration spelling (sections 4.2 to 4.4; stored bytes are table 3 section
4.4's record grammar, optional absent fields omitted): module, parent (the empty string at top level),
name, description, minting, fields lines in table 3's field grammar with the trailing `never`
on a field that never changes, moves lines (none for docs, shown as an empty list), the
`remove: "free"` line (the `doc` container is one of the 24 free containers; `pitfalls`
shows no `remove` key and stays retired), the `original` optional block never field, and no
`kinds` field. The `fields`
list carries only the declared fields; the shared logic adds the four mechanical fields,
which follow the declared fields in stored text. The other twenty-four differ in `name`,
`parent`, `fields`, and `remove`; the summary table and each container's declaration line
give theirs:

```json
{
  "module": "docs",
  "parent": "",
  "name": "doc",
  "description": "a doc of the corpus: its header fields and its piece records",
  "minting": "given",
  "fields": [
    "kind: required line one-of capability|structural|cross-cutting|catalog|conventions|architecture|operational|overview",
    "slug: required line never",
    "repo: required line never",
    "role: optional line",
    "description: required line",
    "sources: optional list",
    "keywords: optional list",
    "upstream: optional line",
    "parent: optional line",
    "children: optional list",
    "original: optional block never"
  ],
  "moves": [],
  "remove": "free",
  "_born": "2026-12-25T08:00:00.000000Z",
  "_changed": "2026-12-25T08:00:00.000000Z",
  "_change": "not_said",
  "_version": 1
}
```

## 6. Open questions for the master

Each question has no ruling behind it; the dispatcher's provisional answer is written in the
row and the table holds to it. Most are the container shapes the master detail's part EIGHT
left undesigned (the declarations of the docs extension's containers) or choices the docs
walk did not reach; where a ruling exists, it is cited and there is no question. The draft's
question on the doc skeleton and final newline, and its question on naming a keyless entry,
are removed: R-ORDER (the human's ruling of 2026-12-25) answered them.

1. Q: How many containers, grouped how, and what declaration vocabulary and id grammar
   (NC1)? One per grammar block shape (25 declarations) or about four generic containers
   (`doc`, `rule`, `pitfall`, an `entry` or `block` for all the rest)? Provisional:
   twenty-five declarations, one per grammar block shape: `doc`, `member_source`, `rule`,
   the twenty-one list-block entry containers, and `repo_version`; no `block` container,
   since a block has a record of its own only where it holds fields of its own (R-ORDER):
   `member_source` and `rule` hold fields of their own and keep their containers, and a list
   block's marker holds no fields of its own and gets no record. Each declaration record is
   spelled as table 3's provisional grammar (module, parent `""` at top, name, description,
   minting, fields lines with trailing `never`, moves lines, the removal line `remove`
   (`"free"` on the 24 containers whose names today's verbs give back, absent retired on
   `pitfalls`; RULED26 ruling two), the `original` optional block never field, no `kinds`
   field, mechanical fields after declared fields). Since no docs container
   asks the shared logic for an id, the docs id grammar (`<slug>-<letter>-<token>`, numbered
   forms, never recycled) stays the docs extension's own (R22), and a keyless or legacy
   entry's generated record id comes from the same draw (R-ORDER; MASTER; NC5). Its address
   is that generated id; the address by place `#N` leaves the entry verb (R-ORDER; W9); a
   keyless contract rule or responsibility is keyed by `ctx docs ids`, which removes its
   generated-id record and creates the id-keyed record in one write list with the fixed
   reason "keyed by ctx docs ids" and its trace, the removed generated-id address answering
   removed and why; a keyless `dependency_rules` entry or other legacy keyless entry keeps
   its generated record id fixed at birth or conversion and is never renumbered (NC5;
   question 1). Why no ruling
   settles the count and vocabulary: R-DOC says the pieces are "in containers the docs
   extension declares" without naming the count, and M20's part 5 estimate "the docs about
   four" was written at A32 before the A33 docs walk and before the grammar's ninety-five
   block fields were mapped. The per-block split lets the shared logic check each block's real
   fields, requiredness, types, and one-of sets by declaration; a generic entry container
   would hold a union of fifty fields and weaken the checks (NC1). The rhythm module's container
   `rhythm` is not one of these containers: it lives in the rhythm module's own namespace and its
   declaration and record shape are table 1 section 2.11, not a docs container; the docs
   extension's two rhythms become records of that container through the installer (section 2.2
   rule 1; W9; questions 14 and 15), so the docs container count stays 25 (NC1).
2. Q: Does the map block `member_source` keep its own container, and what becomes of a list
   block's `@name` marker and of a bare empty list block marker (NC3)? Provisional:
   `member_source` is its own container, one record per doc at
   `<repo>/<slug>/member_source/member_source`, with `pattern` and `sources`, both fields
   declared required so the shared declaration check refuses a record missing either; a list
   block's marker line holds no fields of its own and gets no record (R-ORDER), the marker
   printing from the entries present in its container; a bare empty list block marker with no
   entries has no record and no stored marker, and the conversion drops it by design and
   counts it; 25 containers (NC1). Why: R-DOC says "its rules, pitfalls, list entries, and
   other blocks are records inside it"; R-ORDER says a block has a record of its own only
   where it holds fields of its own; `member_source` is the grammar's only map block besides
   `rule` and holds fields of its own, GRAMMAR declares `pattern` and `sources` required with
   `pattern` needing one capture group, and no ruling spells the stored container's name.
   Alternative: `member_source` sits on a generic block container, or a bare empty marker
   keeps a marker record.
3. Q: Does a natural or composite key field of an entry change in place (as today's
   `ctx docs entry` can edit a component's `name` or a step's `step`), or never (NC4)?
   Provisional: never in place; a key field and an id never change, the docs verbs' field
   check refuses an in-place edit that would rename a record, and a different key is a new
   entry created and the old removed in one write list, because a record's name is its
   stored identity and a name is never correctable (CORR (19); R-NAME; R-RENAME). Why:
   today's DOCSM R21 says a key edits the given fields in place and only an id is refused as
   a field; the record model's names never change and no ruling states whether the docs
   verbs keep the old behavior or refuse the rename.
4. Q: May a doc hold two blocks of the same name (NC6)? Answered by RULED26 ruling one
   (MC7 2186bb8a): a hand-written doc's duplicate block name is one block with both sets of
   entries, the marker kept on the doc record as `original`, and the issue and docs audit name
   it as a duplicate block with the post-migration command that puts it right; a new write's
   duplicate block name still refuses.
5. Q: What is the repo version record's container, key, fields, condition, birth, and
   version hand-keeping (NC7)? Provisional: container `repo_version`, parent none, minting
   given, key `repo_version/<repo>/version`, fields `repo` (never) and `version` (int, raised
   by one in the same write list as every docs write to the repo that changes something);
   the one condition is on the record's `_version` (the version the pipeline read), since the
   private door conditions on a record's version, with the shared logic guaranteeing `version`
   equals `_version` on every write and refusing a mismatch (the alternative is to drop the
   declared `version` field and name `_version` alone). Conversion creates one record for
   each repo that holds docs at `version: 1` and `_version: 1`; a repo's first docs write
   with no record creates it create-only with `if-version=absent` in the same write list, at
   `version: 1` and `_version: 1` with `_born` equal to `_changed`; every later changing write
   raises both by one and leaves one trace on the repo version record; a write that changes
   nothing leaves no trace. Why: R-WRITE names "one small repo version record for each repo,
   its version raised by every docs write to that repo, a write conditioned on that one
   version"; it names no container, key, field shape, birth, or first-write condition, and
   the key shape avoids collision with a two-segment doc key or a four-or-more-segment piece
   key.
6. Q: Do field values render canonically from the declared fields, and what happens to a
   hand-written doc whose source bytes were not canonical (NC8)? Provisional: the extension
   renders each piece's fields by value in the grammar's canonical form (a text value with a
   newline as a block scalar, a one-line text quoted, lists bracketed, word, enum, int, id,
   and bare values as GRAMMAR's edit engine renders them). No stored form bit preserves a
   field written in some other syntax: a non-canonical doc converts and prints canonically,
   its source syntax dropped by design and counted in the conversion proof, with no failure
   and no byte-equal rebuild (R-ORDER). The code graph reads every doc again once after the
   migration, and the fingerprint changes once at the migration and holds after (R-ORDER;
   MASTER reading). Why: R-ORDER drops the print-exactly-as-today aim and the byte-equal
   proof; R-DECL and the A33 part 2 ruling bar a module from storing a raw whole document;
   DOCSM R21's "a field written as one keeps that form" has no stored place under record
   fields; the docs corpus's own records cannot carry an arbitrary hand-written doc's
   non-canonical syntax unless a form or raw field is added, and no ruling names one.
7. Q: Does the doc record carry the shown `slug`, `repo`, and `kind` as fields beside its
   key, do migrated records carry null times (NC9), what does a kind change do, and what
   lines does the reserved `header` key render (NC14)? Provisional: `kind`, `slug`, and
   `repo` are fields of the doc record (the `@doc` line and the header's `repo`), `slug` and
   `repo` never change, and `kind` changes in place with a trace only by `ctx docs write
   --replace` (the whole-doc rewrite; `ctx docs header` refuses a kind change); migrated
   data records omit an unknown `_born` and `_changed` from the stored bytes (null in the
   view alone), with `_change: "not_said"` and `_version: 1` (MCHECK answer twelve); there is no `header` container (R-DOC says the doc is one record with its
   header as fields), and the reserved `header` key renders the `@doc` line and the doc
   record's header fields, then each block in grammar order from its `member_source`, `rule`,
   and entry records, entries by name; no comment or blank line is stored (R-ORDER; ENTITY
   `header()`; DOCSM r-98mvk). Why: R-DOC says a doc is one record `<repo>/<slug>` with its
   header as fields and the shown name a field; the header has eight fields and the `@doc`
   line's kind and slug are not among them; R-TIME and R-MAP say a migrated record carries
   only what is known; ENTITY's reserved `header` key is a surface key and no ruling names a
   record behind it, while its `header()` owns more lines than doc header fields alone.
8. Q: Does a docs write that changes nothing bump the repo version, and what does an
   unchanged `ctx docs write --replace` print (NC10)? DOCSM R18 ("a result equal to the
   stored doc writes nothing and says unchanged") and R-TRACE ("equal bytes leave no
   trace") settle that a no-change write writes nothing and does not bump the repo version;
   the open part is only whether `ctx docs write --replace` on identical bytes prints the
   same unchanged line as the other verbs. Provisional: yes, the same unchanged line and
   nothing written. Why: DOCSM R18 and R-TRACE settle the write and the bump, and no ruling
   names the exact wording for `write --replace`.
9. Q: Are the stored field spellings and record shapes of this table the stored spelling,
   including the mechanical names (`_born`, `_changed`, `_change`, `_version`), the
   declaration record, and the table 1 JSON-like view over the examples? Provisional: yes;
   the names are lowercase, the mechanical fields open with an underscore and follow table
   1 section 1.1, the envelope, trace, declaration record fields, and reserved areas are
   table 3's (module, parent `""` at top, name, description, minting, fields lines with
   trailing never, moves lines, the removal line `remove` with `free` on the 24 containers
   and absent retired on `pitfalls`, the `original` optional block never field, no `kinds`
   field, mechanical fields after declared fields); there are no `skeleton`, `position`, or
   `final_newline` fields (R-ORDER); the stored form is the record grammar of table 3 section
   2.1 with the mechanical fields of section 2.2, and the JSON blocks in section 5 are the
   table 1 section 4 JSON-like view over the same values, not stored bytes (MASTER). Why:
   M20 part EIGHT leaves the declarations of the docs extension's containers undesigned;
   table 3 and step three pin the shared stored form and declaration grammar, and this
   table's names follow them, synced on 2026-12-26.
10. Q: Does the docs data file's key line change, and to what (NC13)? Provisional: yes, it
    changes from `<repo>/<slug>` to admit the doc key `<repo>/<slug>`, the piece keys
    `<repo>/<slug>/<container>/<id>` for the `member_source`, `rule`, and entry containers,
    and the repo version key `repo_version/<repo>/version`; the exact key-pattern spelling is
    the declaration grammar's (table 3, step three), and the extension's `split_key` and scan
    learn the deeper shapes. Why: A33 part 6 ONE says deeper nesting the same; M20 part H
    says the data file keeps the namespace's placement, root, suffix, and key pattern while
    containers move to declaration records; CODE question 4 says the unit's and the docs'
    files change their key lines in the wave; no ruling spells the new key pattern.
11. Q: How is an entry's grammar key value turned into the record id, which characters are
    refused, and what happens to the composite separators (NC11, NC12)? Provisional: the
    record id is the grammar key value (the id, the first field's value, `<from>><to>`, or
    `<direction>:<key>`; a rule's `<category>/<rule-slug>` id) with the one renaming rule
    applied to the whole value: every character the key rule refuses (ASCII letters, digits,
    `. _ -` only; a space, slash, `>`, `:`, apostrophe, `#`, other punctuation, or a
    non-ASCII byte) becomes a dash, and A35RO G widens the rule to a leading dash or
    underscore, a trailing dot, a Windows reserved name, a length cap, a case twin, and a
    collision counter; the shown values stay in their grammar fields; a rule's record id is
    its shown id so renamed (`rust/tests` -> `rust-tests`), and old addresses normalize
    through the same rule. The lists in 3.4 and this question defer to the one renaming rule
    of section 4, widened by A35RO G, and are not exhaustive. Why: R-RENAME says every
    refused character becomes a dash and a two-part id passes the rule; R-DOC says a space or
    a slash becomes a dash, the shown name stays a field, and the old address still finds the
    record; neither spells the id segment for a composite key or whether the block word sits
    before the renamed key value (the container's name does).
12. Q: Where does a docs removal's reason come from (NC15)? Provisional: every docs removal
    verb takes a required `--reason=<text>`: `ctx docs entry ... --remove --reason=<text>`,
    `ctx docs pitfall ... --remove --reason=<text>`, `ctx docs rule ... --remove
    --reason=<text>`, `ctx docs section ... --remove --reason=<text>`, `ctx docs remove
    <repo> <slug> --reason=<text>`, and `ctx docs write --replace --reason=<text>` when the
    rewrite drops any piece (applied to every piece it removes); a missing or empty reason
    refuses rc 1 naming the flag, and the reason lands as each removal item's `why` on the
    trace and the fixed removal record. The new flags and their usage lines are intended
    printed-text changes of R-TEXT (W9). Why: table 3's wire requires a non-empty reason on
    every removal item, while today's writes.rs removal verbs carry no `--reason` flag and a
    `write --replace` that drops pieces has no reason input; no ruling names the source.
    Alternatives: a fixed per-verb reason or an explicit docs exception.
13. Q: Which write-path implementation choices are named choices rather than rulings
    (NC16)? Provisional: W1's split of one listing of the repo's prefix plus one batched
    read (CODE QUESTION 15's provisional, grounded in DOCSGROUND FOUND 10), W2's codec in
    the corpus layer keeping the edit, audit, entity, query, nudge, and grammar engines
    unchanged (DOCSGROUND FOUND 7), and W7's sha256 computed in docs-core from the doc as the
    extension prints it, with code of its own and no dependency, and no fingerprint stored on
    the doc record (DOCSGROUND FOUND 8; R-WRITE names only that the extension computes the
    fingerprint from the assembled doc; R-ORDER says the extension prints it); each is a
    grounding fact or provisional choice, not a ruling, and the master's check adds the
    accepted limit for this wave: the private door carries whole records and no granular
    form, so the docs extension keeps its edit engine and writes its own stretch edits over
    the assembled doc (W2; MASTER). Why: the convention requires every row cite a ruling or
    an NC; these three rest on grounding reports and provisional answers, not a ruling.
14. Q: What shape does the docs upgrade hook hand its record writes back in (NC17)?
    Provisional: one list per doc, as CODE QUESTION 1's provisional says, handed back in the
    private door's wire form (table 3) to migrate, which lands each list through the shared
    loop with the freeze's pass held as a value, no hook told the pass and no child writing.
    Table 4's upgrade row and Q4 state the same one-list-per-doc grouping. The installer, not the
    docs extension's hooks or verbs, also writes the extension's two rhythms as records of the
    rhythm module's container keyed `docs-discipline/<name>` on install and update and removes
    them on uninstall, untraced in this wave like the declarations it writes (A40 rhythms ruling,
    point two; section 2.2 rule 1); the upgrade hook's hand-back stays one list of corpus record
    writes per doc. Why: R-CONVERT and
    A35RO A rule that the hook converts and hands its record writes back for migrate to land,
    never the grouping; table 4 and this table agree on the one list per doc.
15. Q: What does the new docs version's install hook do over an unconverted corpus (NC18)?
    Provisional: it accepts the install, reading the install record's data format behind its
    manifest's, prints one line saying `ctx migrate` is owed, and stops refusing rc 2
    through today's `ctx docs query --index` call (lifecycle.rs `install`), which now
    refuses naming `ctx migrate`; every docs command still refuses rc 1 naming `ctx migrate`
    until the migration has run. Beside the install hook the installer writes the extension's
    two rhythms as records of the rhythm module's container keyed `docs-discipline/<name>`,
    untraced in this wave like the declarations (A40 rhythms ruling, point two; section 2.2 rule
    1), and removes them on uninstall; the install hook itself writes no rhythm record. Why:
    DOCSGROUND QUESTION 3 proposes the acceptance and
    saying migrate is owed; today's hook queries the index and refuses rc 2, so the rule and
    its printed line change. Alternative: refuse the install until migrate runs.
16. Q: What happens to a file under the corpus root that is no doc (NC19)? Provisional: it
    is kept in place untouched, not converted and not refused, and the migration's dry run
    names it; it blocks no migration. Why: DOCSGROUND FOUND 15 notes tests/engine/migrate.test.ts
    plants a `probe.md` under the corpus root expected kept across a migration; DOCSGROUND
    QUESTION 10 lists it among failing inputs with the provisional that the move refuses
    naming the docs command, which would break that expectation, and no ruling settles the
    case.
17. Q: How is an existing doc whose repo or slug the widened key rule refuses converted,
    and what does the old address of a counter-suffixed collision reach (NC20)? Answered by
    MCHECK answer thirteen (MC2 98a938ab): the docs extension resolves an old entry address
    by the entry's shown key field read with the repo, so it reaches the entry whose shown
    key it names and never answers with another record; a missing entry refuses not found.
    Provisional for the rest: an existing doc whose repo or slug the widened key rule
    refuses (a leading dash or underscore, a trailing dot, a Windows reserved device name; R2
    says such a doc stored today stays readable and writable) keeps its shown `repo` and
    `slug` fields and takes its record name through the one renaming rule, its old address
    resolving by its shown key, and the dry run lists the rename; when a renamed name
    collides, the first plain-named record keeps its plain name and the counter-suffixed
    record is reached by its shown key (R-RENAME). Why: R2 tolerates existing such names
    while A35RO G's widened rule refuses new ones, 3.0 assumed doc keys already pass R2, and
    no ruling says whether an existing doc's record name is renamed or how its old address
    resolves beyond MCHECK answer thirteen.
18. Q: What order do the entries inside a block print in, may `layers` and `stages` print by
    their `order` field, and does a doc print with a closing newline (NC21)? Provisional:
    blocks print in the grammar's block order (3.0); the entries of a block print by name,
    the sort key the entry's record name ascending (the one renaming rule applied to its
    shown key or id); the entries of `layers` and `stages` may print by their `order` field
    (dispatcher's choice, the master's reading, not ruled); a doc prints with one closing
    newline, and whether a doc ends with a newline is no stored fact (master's reading, not
    ruled). Why: R-ORDER says blocks in the grammar's order and entries by name, and leaves
    the exact sort key, the layers and stages reading, and the closing newline to the
    dispatcher's choice or the master's reading; no field stores any of them.

Named choice to question index, so every row's NC is answered by a question above: NC1
question 1; NC2 retired (no row cites it; R-ORDER removed the skeleton and `final_newline`);
NC3 question 2; NC4 question 3; NC5 question 1; NC6 question 4; NC7 question 5; NC8 question
6; NC9 question 7; NC10 question 8; NC11 question 11; NC12 question 11; NC13 question 10;
NC14 question 7; NC15 question 12; NC16 question 13; NC17 question 14; NC18 question 15;
NC19 question 16; NC20 question 17; NC21 question 18.

## 7. Census of rows without a source

Every container in section 3 has its declaration line with each field's grammar type and
presence, its field rows each citing a ruling, a master's answer, or a named choice NC1 to
NC21 (NC2 retired), and one example record in section 5 (the 25 containers: 5.2 carries the
`member_source` JSON example, and 5.26 carries the one declaration record; 26 JSON examples
in all, each the table 1 section 4 JSON-like view). Every grammar field (the 8 header fields,
the 95 block fields, the 11 enums' values, the keys, first fields, and block orders tabled in
3.0), every doc structural field (`kind`, `slug`), every member_source, rule, and entry field
(no piece carries a `position`, no doc carries a `skeleton`, and no `final_newline` is
stored: R-ORDER), every repo version field, each declared field's trailing `never` where it
never changes, and the four mechanical fields has its row. Every named choice NC1 to NC21
maps to a question above. The rhythm module's container `rhythm` is not a container of this table
(it sits in table 1 section 2.11), and the rhythm records an extension's install, update, and
uninstall write or remove are the installer's acts, not records of any docs container; the counts
above are unchanged by A40. The containers cover every block of GRAMMAR's 23 and its 8 header
fields; where GRAMMAR and a ruling differ (kind change, shown names, the header reserved key,
the fingerprint, ids, the printed order), the ruling stands and the row says so. Nothing in
this table was built or run; the docs corpus was read through `ctx docs query` and `ctx docs
read`, the docs extension's sources at main `8dc45b2c` were read for the shapes, keys, and
addresses named, and the master's check entry, its dispatcher receipt, and the human's ruling
of 2026-12-25 with the master's word on it were read whole.
