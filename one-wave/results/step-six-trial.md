# Step six lane 7 trial, timings, and graph reread

Run on branch unit/one-wave-records-and-commands at 1538f3bc in worktree .worktrees/one-wave-records-and-commands.

## Build and scratch copy

- ctx release binary: ctx 0.96.0, sha256 aa526e81eb5bcea866af303e1ac207fec53042d046076a2b83e2e023af6644bc.
- docs extension release binary copied to rust/dist/aarch64-apple-darwin/docs: sha256 3335e060f8bcde203e0afa625372f34ebfc48cacebf26215692ddf1f7969c91d.
- Scratch copy: .contexture/tmp/step6-lane7-trial-timings-graph/master-copy, fresh copy of .contexture/tmp/one-wave/step-one/workspace (147 MB, format 1, ctx 0.95.1, docs-discipline 1.15.1), .contexture/runtime symlink pointed at the branch target/release/ctx.
- Docs extension updated at format 1 before migration:
  - `ctx extension install /Users/ahmetegesel/Projects/contexture/.worktrees/one-wave-records-and-commands/extensions/docs-discipline`
  - rc 0, installed docs-discipline 1.16.0 into .contexture/extensions (51 files: 25 added, 26 updated, 0 stale removed, 0 preserved), compose recomposed AGENTS.generated.md.
  - `ctx extension list` rc 0: docs-discipline installed 1.16.0, all 5 declared extensions installed, 0 drift.

## Dry run and migration

- Dry run command in master-copy: `<branch-ctx> migrate --dry-run`, rc 0, 149 stdout lines captured to one-wave/results/migrate-dry-master.txt; stderr preview listed the 87 docs conversion renames.
- Dry run plan: record.format 1 written by ctx 0.95.1; 4 steps in order:
  1. records-2: convert units, store declarations and records, ideas, rhythm files, and unit stamps to format 2.
  2. extension-data-format: 1 module (docs data format 1 -> 2, its upgrade hook runs under the held freeze and its returned record lists land).
  3. record-format: write record.format 2 and record.written-by ctx 0.96.0.
  4. records-cleanup: remove 8410 old documents and 4 old rhythm files after the switch; the backup holds them.
- Dry run counts:
  - units 110 (active 14, closed 96); unit declarations 8 workspace-wide.
  - per-unit lines carry original text columns: original 24210 lines in 3112 records (unit 42, scope 26, finding 114, entry 234, lane 23432, lane journal 362; store declaration lines 2, retired ids 102).
  - dropped total 678: current anchors 110, period markers unit 483, period markers lane 85, rhythm files unowned 0, duplicate rhythms 0.
  - store declarations 3 (detail 1, ideas 1, ideas-rehearsal 1), records 402, details 402.
  - ideas 80; idea declarations 1.
  - rhythms files 6, converted 6; rhythm declarations 1; dropped rhythm files unowned 0 duplicate 0; rhythm files left in place (no @rhythm header) 0 (none).
  - renames 17; cleanup count 8410 old documents and 4 old rhythm files.
- Real migration command in master-copy: `<branch-ctx> migrate`, rc 0.
  - Backup: .contexture/backups/migrate-20261226-201633-23153 (records 8892 files, extensions/docs 12 old docs, old-rhythms 6 files, modules, MANIFEST, config.before). Sample backup doc extensions/docs/workspace/the-record is byte equal to the source copy's old markdown doc.
  - records-2: 33001 records landed through the record path, no change traces.
  - extension-data-format: docs data format 1 -> 2, hook ran after backup under held freeze, 12 record lists landed; docs conversion counts: build 1, components 16, contract 239, dependencies 25, dependency_rules 2, doc 12, edges 1, pitfalls 26, repo_version 1, responsibilities 25, rule 40, run 6, see_also 30, test 4; drops comments 0, blank lines 105, bare markers 0, author order 30, non-canonical 35; 87 renames listed on stderr.
  - record-format: record.format 2, record.written-by 0.96.0.
  - records-cleanup: removed 8410 old documents and 4 old rhythm files after the switch.
  - config after: record.format: 2, record.written-by: 0.96.0.
- Record files after migration:
  - units 32406 (32398 unit records + 8 unit declarations)
  - store 507 (402 records + 3 declarations + 102 retired-id fixed removal records under store/_trace)
  - ideas 81 (80 ideas + 1 declaration)
  - rhythms 7 (6 rhythm records + 1 declaration)
  - sum of those five namespaces 33001, matching records-2 landed count.
  - docs 453 (25 installed declarations under docs/_decl + 428 converted data records: 12 doc records plus pieces and repo_version; migrate created 428 docs lines), all namespaces total 33454 record files.
  - no `_trace` directory in units, ideas, rhythms, or docs; store/_trace has 102 files, all named removed (retired-id fixed removal records), zero other traces.
  - docs data records: 0 files with _born or _changed, 428 with _change not_said and _version 1.
- Post-migration reads in master-copy:
  - `ctx docs audit` rc 0.
  - `ctx docs query --index` rc 0, ends `index complete: 12 entries`.
  - `ctx docs read workspace the-record` rc 0; `ctx docs read --hash workspace the-record` rc 0.
  - old doc keys `ctx docs read workspace <slug>` rc 0 for 12 of 12 slugs (ast-doc-graph, conventions, docs-module, extensions, harness-plugins, modules, operations, store, system-map, testing, the-engine, the-record).
  - old unit addresses rc 0: `ctx unit get unified-ecosystem/task/build-the-record-as-pieces`, `ctx unit get synaptiq-era-design/lane/s3-final-report/recipe`, `ctx unit get one-wave-records-and-commands/task/wire-the-whole-migration-with-its-failure-cases`.
  - old docs rule id rc 0: `ctx docs get workspace/conventions/rule/git/conventional-commits`.

## Timings

Command from worktree: `bun one-wave/timings.ts /Users/ahmetegesel/Projects/contexture/.contexture/tmp/step6-lane7-trial-timings-graph/master-copy --ctx=<worktree>/target/release/ctx --out=one-wave/results/timings-migrated.json`
Result: all probes exit_codes [0,0,0], 3 runs each. timings-migrated.json holds this run (workspace and binary sha above).

| probe | today median ms (timings.json, ctx 0.95.1) | migrated median ms (ctx 0.96.0) | ratio vs today | over 2x |
|---|---:|---:|---:|---|
| unit_load (page 1) | 35.785 | 167.941 | 4.69x | yes |
| get_one_task | 7.226 | 10.722 | 1.48x | no |
| unit_list | 527.510 | 139.361 | 0.26x | no |
| search | 835.139 | 2822.439 | 3.38x | yes |
| refs_to | 10577.804 | 2729.474 | 0.26x | no |
| docs_query | 15.820 | 48.947 | 3.09x | yes |
| docs_write | 219.357 | 169.216 | 0.77x | no |

Reasons for reads over 2x today's:
- unit_load 4.69x: record load plans the migrated format 2 unit namespace of 32406 record files across 110 units (plus 8 declarations); page 1 fires no load-end hook, so the 167.941 ms is record load and paging cost, not the docs hook.
- search 3.38x: record search scans the whole migrated unit namespace of 32406 record files, against the old search over old documents.
- docs_query 3.09x: docs query now reads the declared record corpus through the docs record path (453 docs namespace files: 12 doc records, 428 data piece records, 25 declarations) and assembles the printed doc, against 12 flat markdown files.

### Unit load docs load-end hook share

Made a scratch copy hook-off-copy from master-copy with only the `# hook: load-end bin/docs lifecycle load-end` line removed from .contexture/extensions/modules/docs/module. 5 runs each, same branch binary, medians ms:

| probe | docs load-end hook active | hook removed | difference |
|---|---:|---:|---:|
| unit load portable-runtime page 1 | 158.191 | 161.167 | noise, hook not fired on page 1 |
| unit load portable-runtime last page 11 (load complete) | 455.332 | 198.993 | 256.339 ms hook cost |

The previous 170 ms unit_load timing is the page 1 probe: load-end fires only after the last page, so of that 170 ms the docs load-end hook share is 0; the page 1 cost is record load planning. On the last page load-end fires the docs hook (active output adds 5 CONTEXT NUDGE blocks, 24 extra lines; hook-off output has none) and costs 256.339 ms, 2.29x the 198.993 ms hook-off last-page load.

## ast-doc-graph reread after migration

Commands in master-copy:
- Fresh index: `ctx ast-doc-graph index --repo-root . --clean` rc 0, real 0.87 s. Output: FORMAT graph/1, MODULE docs, SOURCES 0, SYMBOLS 0, EDGES 12 (DEFINES 12), DOCS 12, RULES 281, PITFALLS 26, INDEXED_FILES 12. Every doc's printed fingerprint changed at migration: all 12 old markdown sha256 values differ from the 12 new `ctx docs read --hash` values (12 of 12 changed), so the fresh index reread every doc once; graph indexed_files has 12 doc entries under docs/workspace/<slug>.md with mode read.
- Fingerprint hold: all 12 graph indexed_files hashes equal current `ctx docs read --hash workspace <slug>` hashes, 12 of 12 match.
- Delta: `ctx ast-doc-graph index --repo-root . --delta` rc 0, real 0.08 s, empty stdout and stderr (zero doc changes). graph.json sha256 5ac15998dd272133f08177fd13612224c3915016286fdd14b105cdb0b2536ea8 and mtime 1798309397, size 618154 unchanged before and after a second delta rc 0, so delta holds the 12 fingerprints and rereads none. `ctx ast-doc-graph query stats` reports DOCS 12, RULES 281, PITFALLS 26.

## Checks

- Root live workspace unchanged: `/Users/ahmetegesel/.local/bin/ctx docs audit` in /Users/ahmetegesel/Projects/contexture rc 0; root git status clean on main.
- Worktree tests: `bun support/closed-list.ts` from worktree tests rc 0: closed list: ok (1645 starting cases, 87 hook starts, 165 cargo starts, 21 projects, 2375 rows), unchanged.
- No product code changes in this lane; edits only one-wave/results/migrate-dry-master.txt, one-wave/results/timings-migrated.json, and new one-wave/results/step-six-trial.md.
- Scratch directory .contexture/tmp/step6-lane7-trial-timings-graph removed after extracting these numbers.

## Risks

- Timings variance: docs_write runs 412.513, 157.861, 169.216 ms with one warmup-like outlier; unit_list runs 161.117, 139.361, 137.326 ms; page 1 active vs hook-off differs by about 3 ms of noise. Medians are reported.
- Trial observation outside this lane's write scope: direct old store address `ctx store get detail/unified-ecosystem--build-the-record-as-pieces--20` and `ctx store list detail` refuse container detail not declared, and `ctx unit get store#detail/unified-ecosystem--build-the-record-as-pieces--20` refuses names nothing, although the record exists at .contexture/store/detail/unified-ecosystem--build-the-record-as-pieces--20 and store/_decl/detail exists; the store verbs still look for containers/<name> declarations rather than migrated _decl/<name>. Flagged for dispatcher review.
- Open question 2026-12-26-event-1798307815 on driver-extension lifecycle under the format 1 gate and format 2 mover remains open; 17 driver lifecycle tests are skipped pending that ruling at branch head 1538f3bc.
- Step six review, harden, and final verification lanes remain ahead; nothing merged, pushed, released, or installed.
