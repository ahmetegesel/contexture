# Step six trial, timings, graph reread, raw logs, and old-address census

Run at trial head 539b101434a6f1e1782b678262a3effa4e83b31f with branch ctx 0.96.0 binary sha256 5c058361b7540a037da8672f323b6caf11c23abb3c3c8ed7cc4c642644ed6aca and docs extension binary sha256 3335e060f8bcde203e0afa625372f34ebfc48cacebf26215692ddf1f7969c91d (step-six-build.txt). The worktree head moved to 20a9275ed104edc84cb952de0c13cf1cb7e5a8d3 during the lane, changing only one-wave/tables/README.md, docs-containers.md, door-and-record-form.md, and unit-containers.md; no product code changed (step-six-build.txt). Every number below recomputes from a raw file committed in one-wave/results.

## Raw files

- step-six-build.txt: trial head, worktree head at capture, binary versions and sha256, source and scratch sizes.
- timings.json: today's baseline timings (ctx 0.95.1). timings-migrated.json: raw timings.ts output at trial head.
- hook-share.json and step-six-load-page1-active.txt, step-six-load-page1-off.txt, step-six-load-last-active.txt, step-six-load-last-off.txt: 5-run hook-share arrays, stdout line counts, CONTEXT NUDGE counts, and saved probe output.
- migrate-dry-master.txt, step-six-dryrun-stderr.txt: dry-run stdout and stderr.
- step-six-migrate-stdout.txt, step-six-migrate-stderr.txt: real migration stdout and stderr.
- step-six-backup-inventory.txt, step-six-record-counts.txt: backup file inventory and migrated record counts.
- step-six-post-reads.txt, step-six-docs-audit-stdout.txt, step-six-docs-audit-stderr.txt, step-six-docs-index.txt, step-six-docs-index-stderr.txt, step-six-docs-read-the-record.txt, step-six-docs-read-hash.txt: post-migration read transcripts and outputs.
- step-six-extension-list.txt: extension list after docs-discipline 1.16.0 install.
- step-six-graph-fresh-stdout.txt, step-six-graph-fresh-stderr.txt, step-six-graph-delta-stdout.txt, step-six-graph-delta-stderr.txt, step-six-graph-delta2-stdout.txt, step-six-graph-delta2-stderr.txt, step-six-graph-stats.txt, step-six-graph-query-stats.txt, step-six-graph-hash-compare.txt: graph fresh index, delta runs, graph.json statistics, and hash comparison.
- old-address-census.ts and step-six-old-address-census.json: census script and its output.
- step-six-legacy-refusals-probe.txt and step-six-old-head-section-probe.txt: probes of the renamed legacy journal slugs and old @head report section reads.
- counts.json: step one's census of the master source copy.

## Build and scratch copy

- ctx release binary: ctx 0.96.0, sha256 5c058361b7540a037da8672f323b6caf11c23abb3c3c8ed7cc4c642644ed6aca (step-six-build.txt).
- docs extension binary at extensions/docs-discipline/rust/dist/aarch64-apple-darwin/docs: sha256 3335e060f8bcde203e0afa625372f34ebfc48cacebf26215692ddf1f7969c91d (step-six-build.txt).
- Master source copy: .contexture/tmp/one-wave/step-one/workspace, 147M, format 1 written by ctx 0.95.1 (step-six-build.txt, migrate-dry-master.txt, counts.json).
- Fresh trial copy: .contexture/tmp/step6-raw-logs-and-old-address-census/master-copy, runtime pointed at the branch binary; docs-discipline 1.16.0 installed from the worktree extension folder at format 1. step-six-extension-list.txt shows docs-discipline installed 1.16.0 and 5 declared, 5 installed, 0 drift.

## Dry run and migration

- Dry run stdout: migrate-dry-master.txt, 149 lines. Dry run stderr: step-six-dryrun-stderr.txt, 88 lines: a `docs upgrade: renames:` header and 87 rename lines.
- Dry run plan (migrate-dry-master.txt): record.format 1 written by ctx 0.95.1; 4 steps in order:
  1. records-2: convert units, store declarations and records, ideas, rhythm files, and unit stamps to format 2.
  2. extension-data-format: 1 module (1 upgrade), docs data format 1 to 2, its upgrade hook runs under the held freeze and its returned record lists land.
  3. record-format: write record.format 2 and record.written-by ctx 0.96.0, now written by ctx 0.95.1.
  4. records-cleanup: remove 8410 old documents and 4 old rhythm files after the format switch; the backup holds them.
- Dry run counts (migrate-dry-master.txt):
  - units 110 (active 14, closed 96); unit declarations 8 workspace-wide.
  - per-unit original text columns: original kept 24210 lines in 3112 records (unit 42, scope 26, finding 114, entry 234, lane 23432, lane journal 362; store declaration lines 2, retired ids 102).
  - tasks 1217 (todo 96, in progress 10, done 1111), scopes concluded 1111, dropped 0; findings 1156 with 44 supersedes links; entries 9610 (live 3805, closed 5805); period markers dropped 483 unit journal and 85 lane journal, 568 total.
  - lanes 2664 (recipes 2664, journals 2662, reports 2645); lane entries 17641 (live 17607, closed 34); lane anchors dropped 85.
  - store declarations 3 (detail 1, ideas 1, ideas-rehearsal 1), records 402, details 402; ideas 80 (DROPPED 15, OPEN 30, PICKED 35), idea declarations 1.
  - rhythms files 6, converted 6, rhythm declarations 1; dropped rhythm files unowned 0, duplicate 0; rhythm files left in place (no @rhythm header) 0 (none); stamps carried 49, failed 0; renames 17; modules declaring nothing none.
  - dropped total 678: current anchors 110, period markers unit 483, period markers lane 85, rhythm files unowned 0, duplicate rhythms 0.
- Real migration stdout: step-six-migrate-stdout.txt, 589 lines; stderr: step-six-migrate-stderr.txt, 104 lines. The stdout step lines show:
  - backup: .contexture/backups/migrate-20261226-211946-35745 (basename in step-six-backup-inventory.txt).
  - records-2: 33001 records landed through the record path, no traces; step records-2 done, stamped.
  - extension-data-format: docs data format 1 to 2, upgrade hook runs under the held freeze, 12 record lists landed; step done, stamped. Conversion counts and drops (step-six-migrate-stderr.txt): build 1, components 16, contract 239, dependencies 25, dependency_rules 2, doc 12, edges 1, pitfalls 26, repo_version 1, responsibilities 25, rule 40, run 6, see_also 30, test 4; drops comments 0, blank lines 105, bare markers 0, author order 30, non-canonical 35; 87 renames.
  - record-format: record.format 2 and record.written-by 0.96.0; step done, stamped.
  - records-cleanup: removed 8410 old documents and 4 old rhythm files after the switch; step done, stamped.
  - final line: `migrated: 4 steps; record.format 2, written by ctx 0.96.0`.
- Backup inventory (step-six-backup-inventory.txt): backup total files 8913; records files 8892 (unit 8407, ideas 80, store 405); old docs files 12; old rhythms files 6; modules files 1; MANIFEST and config.before make the remainder of 8913. Old docs list has the 12 workspace slugs; old rhythms list has 6 files. Sample byte equality: backup extensions/docs/workspace/the-record and source copy .contexture/docs/workspace/the-record.md both sha256 601c6f6b1f959018f62bab94486a0cb26b0cbda5a7bee7ae23573b903117c759, cmp rc 0.
- Record files after migration (step-six-record-counts.txt): config record.format 2, record.written-by 0.96.0.
  - units total 32406 (8 declarations under _decl, 32398 data records, 0 _trace).
  - store total 507 (3 declarations under _decl, 102 files under _trace all named removed, 0 other traces, 402 data records).
  - ideas total 81 (1 declaration, 80 data records); rhythms total 7 (1 declaration, 6 data records).
  - sum of units, store, ideas, rhythms = 32406 + 507 + 81 + 7 = 33001, matching records-2 landed count.
  - docs total 453 (25 declarations under _decl, 428 data records: workspace subdir 427 files, comprising 12 top-level doc record .md files and 415 piece records, plus repo_version 1 file); all namespaces total 33454 record files.
  - docs data records: 0 files with _born, 0 with _changed, 428 with `_change: "not_said"`, 428 with `_version: "1"`.
- Post-migration reads (step-six-post-reads.txt):
  - ctx docs audit: rc 0, stdout 0 lines, stderr 0 lines.
  - ctx docs query --index: rc 0, 13 lines, last line `index complete: 12 entries`.
  - ctx docs read workspace the-record: rc 0, 73622 stdout bytes (step-six-docs-read-the-record.txt).
  - ctx docs read --hash workspace: rc 0, 12 lines (step-six-docs-read-hash.txt); the-record hash line is 7a2499b083a7a4bf9d8fbcef0e38671bf6bceddf542c20406334944868fc8efe.
  - old doc keys, old unit addresses, old docs piece addresses, and every other old address: see the old-address census below (step-six-old-address-census.json), not a sample.

## Timings

Command from worktree: `bun one-wave/timings.ts <master-copy> --ctx=<worktree>/target/release/ctx --out=one-wave/results/timings-migrated.json`. Raw output is timings-migrated.json; baseline today is timings.json (ctx 0.95.1). Every probe exit_codes array in both files reads [0, 0, 0]; 3 runs each.

| probe | today median ms (timings.json, ctx 0.95.1) | migrated median ms (timings-migrated.json, ctx 0.96.0) | ratio vs today | over 2x |
|---|---:|---:|---:|---|
| unit_load (page 1) | 35.785 | 180.589 | 5.05x | yes |
| get_one_task | 7.226 | 11.822 | 1.64x | no |
| unit_list | 527.510 | 153.588 | 0.29x | no |
| search | 835.139 | 3007.014 | 3.60x | yes |
| refs_to | 10577.804 | 2937.233 | 0.28x | no |
| docs_query | 15.820 | 53.528 | 3.38x | yes |
| docs_write | 219.357 | 155.884 | 0.71x | no |

Reasons for reads over 2x today's (record counts from step-six-record-counts.txt, migrate-dry-master.txt):
- unit_load 5.05x: record load plans the migrated format 2 unit namespace of 32406 record files across 110 units plus 8 declarations; the unit_load probe is page 1, which fires no load-end hook, so the 180.589 ms is record load and paging cost, not the docs hook.
- search 3.60x: record search scans the whole migrated unit namespace of 32406 record files, against the old search over old documents.
- docs_query 3.38x: docs query reads the declared record corpus through the docs record path (453 docs namespace files: 25 declarations and 428 data records, 12 doc records, 415 piece records, 1 repo_version) and assembles the printed doc, against 12 flat markdown files.

Timing variance in raw arrays: docs_write runs are 371.104, 155.884, 144.243 ms; unit_list runs are 828.314, 153.588, 142.788 ms; medians are reported.

### Unit load docs load-end hook share

A hook-off copy of the migrated master copy had only the `# hook: load-end bin/docs lifecycle load-end` line removed from .contexture/extensions/modules/docs/module. 5 runs each variant, same branch binary; raw arrays, line counts, and nudge counts are in hook-share.json, medians derived from runs_ms:

| probe | docs load-end hook active | hook off | difference |
|---|---:|---:|---:|
| unit load portable-runtime page 1 | 176.911 | 170.566 | 6.345 ms, noise; hook not fired on page 1 |
| unit load portable-runtime last page 11 (load complete) | 594.860 | 321.040 | 273.820 ms hook cost |

Page 1 active and off both write 126 stdout lines with 0 CONTEXT NUDGE blocks, and their saved outputs have the same sha256 e3c9be0c0c9e5ec992a7b8fa147aa1d1709571d1431a2b8fadba5572f195cef7; load-end fires only after the last page, so page 1 hook share is 0. On the last page load-end fires the docs hook: active output has 41 lines and 5 CONTEXT NUDGE blocks (step-six-load-last-active.txt), hook-off has 17 lines and 0 blocks (step-six-load-last-off.txt), so active adds 24 lines; hook cost is 273.820 ms, 1.85x the 321.040 ms hook-off last-page load.

## ast-doc-graph reread after migration

Commands in the migrated copy (raw outputs in step-six-graph-* files):
- Fresh index `ctx ast-doc-graph index --repo-root . --clean`: step-six-graph-stats.txt records fresh_rc 0 and 0.859 seconds; step-six-graph-fresh-stdout.txt prints @graph_loaded with FORMAT graph/1, MODE read, MODULE docs, SOURCES 0, SYMBOLS 0, EDGES 12 (DEFINES 12), DOCS 12, RULES 281, PITFALLS 26, INDEXED_FILES 12.
- Fingerprint change and hold (step-six-graph-hash-compare.txt): totals old_docs 12, graph_indexed_doc_entries 12, old_differs_from_new 12, graph_equals_docs_read 12. Every old backup doc hash differs from the new docs read hash, and every graph indexed_files hash equals the docs read --hash value; graph mode read for all 12.
- Delta `ctx ast-doc-graph index --repo-root . --delta`: step-six-graph-stats.txt records delta_rc 0, 0.080 seconds, delta stdout bytes 0, delta stderr bytes 0; graph sha256 c02af2ffb4797ac831ec71a847b4d50fdbb98197f656e0580bab17f32a7153db, size 618166, mtime 1798313019 are identical after fresh and after delta. A second delta records delta2_rc 0, stdout 0 bytes, stderr 0 bytes, and the same sha256, size, and mtime; so delta holds the 12 fingerprints and rereads none.
- Query stats (step-six-graph-query-stats.txt): DOCS 12, RULES 281, PITFALLS 26.

## Old-address census

Script: one-wave/results/old-address-census.ts. Command used: `bun one-wave/results/old-address-census.ts <migrated-root> <backup-dir> <ctx-bin> step-six-old-address-census.json`. Raw output: step-six-old-address-census.json; it records the ctx binary sha256, every category's counts, every refusal with rc and exact stderr, and the answer-content check with its full empty list.

Method: the script reads the old format-1 corpus from the migration backup (`backup/records/unit` and `backup/extensions/docs`), never from the migrated record. Unit addresses come from the 110 old unit dirs, every `@task` line (mapped to old task path), `@finding` line, `@entry` line in the unit journal, every lane directory's recipe, report, and journal, every `@entry` line in a lane journal, and every old section name in each recipe and report: strict column-0 `<IDENT> ::` heads (the old `section_head` rule) and exact column-0 `@<NAME>` and `@claim <NAME>` heads. Docs addresses come from the 12 old docs: one `ctx docs read <repo> <slug>` doc address per doc, one header entity per doc, every `@rule` block as `rule/<category>/<slug>`, every id-keyed entry (`responsibilities`, `contract`, `pitfalls`, `caveats`) as `<repo>/<slug>/<id>`, and every other keyed entry by the grammar's key spec (`dependencies/<target>`, `see_also/<ref>`, `edges/<direction>:<key>`, `run|build|test/<step>`, `components/<name>`), keys encoded as `ctx docs get` takes them. The 2 `dependency_rules` entries have grammar key none (`key=none`) and had no old get key; they are counted as the named remainder, not asserted. Unit addresses are asserted in batches of 100 through `ctx unit get <address>...` with a per-address rerun on any non-zero batch; docs addresses are asserted one call each through `ctx docs get` and `ctx docs read`. Because a missing report section answers rc 0 with an empty body in the current get, report-section addresses are also checked for at least one non-empty body line beyond the header.

Counts (step-six-old-address-census.json): 68693 addresses enumerated, 68679 rc0, 14 refused; plus 2 keyless docs entries not addressable.

| category | addresses | rc0 | refused |
|---|---:|---:|---:|
| unit | 110 | 110 | 0 |
| task_to_scope | 1217 | 1217 | 0 |
| finding | 1156 | 1156 | 0 |
| entry | 9610 | 9610 | 0 |
| lane_recipe | 2664 | 2664 | 0 |
| lane_recipe_section | 12470 | 12470 | 0 |
| lane_report | 2645 | 2645 | 0 |
| lane_report_section | 18081 | 18081 | 0 |
| lane_journal | 2662 | 2662 | 0 |
| lane_journal_entry | 17641 | 17627 | 14 |
| docs_doc | 12 | 12 | 0 |
| docs_header | 12 | 12 | 0 |
| docs_rule | 40 | 40 | 0 |
| docs_id_keyed | 290 | 290 | 0 |
| docs_other_keyed | 83 | 83 | 0 |

The unit, task, finding, entry, lane, journal, and recipe counts match counts.json and migrate-dry-master.txt exactly: 110 units, 1217 tasks, 1156 findings, 9610 entries, 2664 lanes with 2664 recipes, 2662 journals, 2645 reports, 17641 lane entries. Docs keyed counts match the conversion counts: 12 docs and their 12 headers, 40 rules, 290 id-keyed entries (239 contract, 26 pitfalls, 25 responsibilities), 83 other keyed entries (25 dependencies, 30 see_also, 16 components, 6 run, 4 test, 1 build, 1 edges), plus 2 keyless dependency_rules entries named as remainder.

Refusals, named exactly (all 14 in step-six-old-address-census.json `refusals` with rc 1 and stderr `refused: get: <address> names nothing; check the address`):

- piri-workspace-integration/lane/poc-review/journal/2026-09-10T00:23:10+03:00
- piri-workspace-integration/lane/poc-review/journal/2026-09-10T00:24:30+03:00
- piri-workspace-integration/lane/poc-review/journal/2026-09-10T00:27:00+03:00
- piri-workspace-integration/lane/poc-review/journal/2026-09-10T00:27:45+03:00
- piri-workspace-integration/lane/poc-review/journal/2026-09-10T00:27:55+03:00
- piri-workspace-integration/lane/machinery-code/journal/2026-09-10T00:31:30+03:00
- piri-workspace-integration/lane/machinery-code/journal/2026-09-10T04:09:00+03:00
- piri-workspace-integration/lane/machinery-code/journal/2026-09-10T04:09:30+03:00
- piri-workspace-integration/lane/machinery-code/journal/2026-09-10T04:10:30+03:00
- piri-workspace-integration/lane/machinery-code/journal/2026-09-10T04:11:00+03:00
- piri-workspace-integration/lane/machinery-review/journal/2026-09-10T04:12:30+03:00
- piri-workspace-integration/lane/machinery-review/journal/2026-09-10T04:15:00+03:00
- piri-workspace-integration/lane/machinery-review/journal/2026-09-10T04:15:40+03:00
- piri-workspace-integration/lane/machinery-review/journal/2026-09-10T04:16:00+03:00

Cause: these 14 old lane journal slugs are timestamps with colons; migrate-dry-master.txt lists the 17 renames and renames them by the renaming rule to dash forms (for example 2026-09-10T00:23:10+03:00 -> 2026-09-10T00-23-10-03-00). step-six-legacy-refusals-probe.txt shows all 14 renamed dash forms answering rc 0. The old colon path is not mapped by the new get; the same probe shows the root v0.96.0 ctx on the live old workspace exiting rc 1 on the colon path (malformed path), so these legacy slugs were not valid old get paths either; they are named here because the census enumerates every old @entry slug.

Empty answers (not refusals; step-six-old-address-census.json `answer_content`): 3284 of the 18081 lane_report_section addresses answer rc 0 with an empty body. All 3284 are via old @heads: empty_by_head_kind records 1689 claim and 1595 at; empty_by_head_name records 302 at:orientation, 267 at:risks, and 1026 other at-head names. The remaining 14797 strict `<NAME> ::` report sections answer with content; recipe section addresses all answered rc 0 because the old recipe section path normalizes to the lane brief. step-six-old-head-section-probe.txt shows the root v0.96.0 ctx answering `hook-system/lane/review-arc/report/orientation` and `/report/pf-ac-audit` with their old spans; on the migrated copy the report text is preserved in the report or original text but these @head addresses answer empty because get returns rc 0 with no body for a missing stored report section. The full list of the 3284 addresses is in step-six-old-address-census.json `answer_content.empty_list`. This is a named answer-content gap, not a refusal; the census exit code is 1 because of the 14 refusals.

## Remaining for the final-head refresh

This lane ran at trial head 539b1014 with the binary built there. A final refresh of these results at the final step six head after harden and final verification still remains; the worktree head at capture 20a9275e changed only one-wave/tables files, no product code. The branch draft one-wave/drafts/docs-module.md refresh and the planted-break proof for the 539b1014 store fix are outside this lane and remain for their owners.
