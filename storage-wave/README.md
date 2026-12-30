# Storage wave: step-one census tools and the closing-five gate

Tracked tools and the frozen before form for step one of unit storage-inside-the-process, with the
closing task five non-blind library counter and child_starts ceiling gate beside them. Every tool
is Bun TypeScript and runs from the worktree root. Nothing here merges, pushes, releases, or
installs, and no tool runs a binary against the live workspace.

## Files

- `storage-wave/census.ts`: runs the 15 pinned daily verb rows on a scratch workspace copy, with
  the three counter files on and off, then times each row (one warm run plus five timed runs,
  counter environment unset), selects the heaviest active unit by load page count, copies the load
  page traces, and probes the search listing through `storage-wave/bin/resolver-tap.ts`.
- `storage-wave/count-log.ts`: counts one logged test run (`worker-*.jsonl`) into set totals and
  per-project counts, or reads one machine case from its logged run.
- `storage-wave/check-before.ts`: validates `storage-wave/results/before.json` against the frozen
  schema, the pinned cut and hashes, the ordered-subsequence and killed-shim-only counter parity
  rules, the tracked trial schema, the machine-case raw path role, the raw file manifest, and every
  sum that can be recomputed from the raw rows.
- `storage-wave/gate.ts`: chains the nine gate checks of the census blueprint. Check 3 is the
  library counter non-blind check (`tests/support/counter-check.ts` on the fast log) and check 2
  is the exact-line `storage-counter` harness test; step one's `before.json` and `check-before`
  keep the historical shim parity record.
- `storage-wave/bin/resolver-tap.ts`: the census-only resolver wrapper that forwards argv, stdin,
  stdout, and stderr byte for byte and appends one pinned JSONL tap line. It belongs to step one's
  frozen census evidence.
- `storage-wave/two-versions.ts`: the two-versions proof between the program of before and the new
  branch program over one shared format-2 workspace; the last round's merge pins the before to
  `ctx-a8096ef9` built from main's merged commit `a8096ef9`.
- `storage-wave/results/`: the committed `before.json` and small raw files of the census lane, the
  step-four profile, `step-five-two-versions.json` (step five's result kept as history),
  `closing-two-versions.json` (the last round's merge result), `step-seven.json` (the non-blind
  library counter gate, the final logged fast and heavy sets, the ceiling hand-raise and lowering
  to measured, timings, machine case, plants, proofs, and the raw-file manifest with sha256 sums),
  and `closing-five.json` (closing task five's schema `storage-wave-closing-five/1`: the fresh
  logged fast, fast-2 and heavy runs on the merged tree with product calls, storage calls and
  child starts per project, walls, binary and log shas, targeted heavy repeat ranges, the rebased
  69-row table sha256, README figures, step-one and step-seven reconciliation, and raw sources).

## Scratch and path rules

Every temporary or scratch path a tool accepts must resolve strictly under
`<worktree>/.contexture/tmp/`: the scratch copy root (`--copy`), the fresh copies, the census
scratch folder (`--scratch`), and self-test fixtures. A path outside `.contexture/tmp` refuses rc 2.
Outputs (`--out`, `--raw-dir`, `--before`) must stay inside the worktree. Tools never read or write
outside the worktree, never touch the live drawer, and never use the system temp folders: child
processes of the census get `TMPDIR`, `TEMP`, and `TMP` set to the census scratch folder.

The census copy's runtime anchor `.contexture/runtime` must resolve to a binary whose bytes equal
the binary passed as `--binary`, and the placed tools
(`.contexture/storage/scripts/driver-resolver`, `.contexture/storage/drivers/posix/driver`) must
resolve through that anchor. The census checks this and refuses rc 1 when the copy still points at
another binary. The run binary for daily verb rows and the search probe is the branch binary with
the counter code, pointed to by the scratch copy for the census run.

## CTX_TEST_ env values and counter format

The counter writes only when the test suite hands its values in; with them unset or empty it reads
and writes nothing.

- `CTX_TEST_STORAGE_LOG`: standing storage call lines, one per call. A plain call is its operation
  name (`store.get`, `record.list`); a `store.batch` call is the operation name, one space, and the
  number of `action=` lines in its payload (`store.batch 3`).
- `CTX_TEST_STORAGE_TRACE`: JSONL per storage call, `{"op":"...","args":["..."],"writes":N}` with
  `writes` only on a batch call. Strings escape backslash, quote, newline, carriage return, tab,
  and control characters.
- `CTX_TEST_CHILD_LOG`: one line `child` per child start through the storage entry's child hook.

The launch log's call lines carry `storage` (array of counter lines, or null when uncovered),
`children` (integer child starts), and `signal` (null on a normal exit, or the terminating signal
name). The library counter writes on every platform and never sees a child of the product. The
POSIX shim and its `storage_shim` log field were retired from new-run gating at step seven; a
legacy log may still carry the field, but new logs carry no `storage_shim`. Step one's frozen
`before.json` and `check-before.ts` keep the historical ordered-subsequence and killed-shim-only
parity record of the shim against the library counter untouched (fast 9179 calls, 8545 with shim,
15693 entries equal, 0 mismatch; heavy 3581 calls, 3571 with shim, 7178 entries equal, 17 killed
shim-only). New-run gating keeps the counter non-blind by two checks: the exact-line
`tests/harness/storage-counter.test.ts` (gate check 2) pins the read and write library lines and
the child count on the in-process path, and `tests/support/counter-check.ts <log-dir>` (gate
check 3) reads a logged run's worker files and exits 0 with `counter: ok (<N> calls, <C> covered
calls, <E> storage entries, <H> child starts)` only when every call line carries a string array
or null `storage` and a non-negative integer `children` and at least one call carries a nonempty
`storage` array; a blind counter (no nonempty storage array) exits 1, and usage,
a missing or unreadable log folder, no worker file, no call lines, or a malformed worker line
exits 2.

## Pinned daily verb rows

The 15 rows in order, each run with `CTX_CEILING_DIRECTORIES=<copy root>` (or the fresh copy root),
cwd set to that root, and the three counter files under `<scratch>/runs/<row>/env-on/`. Row 9 is
the write row: every run of it (env-on, env-unset, warm, and each of the five timed runs) starts on
a fresh copy under `<scratch>/fresh/`, removed after the run.

| # | name | argv | fresh copy |
| --- | --- | --- | --- |
| 1 | `version` | `--version` | no |
| 2 | `unit-list` | `unit list` | no |
| 3 | `unit-load-page1` | `unit load <heaviest> 1` | no |
| 4 | `unit-load-last` | `unit load <heaviest> <N>` | no |
| 5 | `unit-get-task` | `unit get unit#storage-inside-the-process/task/count-what-starts-with-a-counter-that-can-see-it` | no |
| 6 | `unit-board` | `unit board storage-inside-the-process` | no |
| 7 | `unit-search` | `unit search record --limit=20` | no |
| 8 | `unit-refs-to` | `unit refs-to unit#storage-inside-the-process/task/count-what-starts-with-a-counter-that-can-see-it` | no |
| 9 | `unit-note-add` | `unit note add storage-inside-the-process --what=census before probe` | yes |
| 10 | `unit-diagnose` | `unit diagnose` | no |
| 11 | `store-get-detail` | `store get detail/unified-ecosystem--build-storage-called-inside-the-process--11` | no |
| 12 | `store-list-containers` | `store list containers` | no |
| 13 | `store-search-inside` | `store search inside --container=detail --limit=20` | no |
| 14 | `config-get-search-timeout` | `config get search.timeout` | no |
| 15 | `rhythm-list` | `rhythm list` | no |

Row 1 is the control: storage `[]`, zero children, rc 0. Row 3's output supplies `N` from its
`LOAD INCOMPLETE (page 1 of N)` line, or `1` from `LOAD COMPLETE: pages 1/1`; a malformed page line
stops the run. The heaviest unit rule: parse active unit names from `ctx unit list`, run
`ctx unit load <name> 1` for each, parse each page count, select the largest count with ties by
bytewise unit name, and record every candidate.

For each row the census records `name`, `argv`, `cwd`, `fresh_copy`, `rc`, `runs_ms` (five),
`median_ms`, `min_ms`, `max_ms`, `storage`, `storage_count`, `children`, `trace`, `output`
(`stdout_bytes`, `stdout_sha256`, `stdout_lines`, `stderr_bytes`, `stderr_sha256`), and
`counter_inert`. `counter_inert` is proven by a second run with the three `CTX_TEST_` values unset:
rc, stdout sha256, and stderr sha256 must all equal the env-on run, otherwise the census stops red.
Timings use one warm run set aside and five timed runs with the counter environment unset; the
statistics are rounded to three decimals. `stdout_lines` counts lines after dropping one trailing
newline.

## Census usage

```
bun storage-wave/census.ts --dry-run --copy=<copy> --binary=<branch ctx> [--heaviest=<unit> --page-count=<N>]
bun storage-wave/census.ts --copy=<copy> --binary=<branch ctx> --scratch=<scratch> --raw-dir=storage-wave/results/raw --merge=storage-wave/results/before.json --out=storage-wave/results/before.json
bun storage-wave/census.ts --self-test
```

Dry run prints the discovery and row commands, env paths, the write row's fresh copy rule, and the
search probe line without invoking any product. `--heaviest` and `--page-count` are dry-run display
options only; a real run selects the heaviest unit mechanically and refuses those two flags.

A real census writes the raw trace copies `storage-wave/results/raw/load-page1.trace.jsonl`,
`load-last.trace.jsonl`, `search-listing.trace.jsonl`, and `search-listing.tap.jsonl` under
`--raw-dir`, and emits or merges these `before.json` fields: `machine` (`uname`, `cpu`,
`load_average_before`, `binary_sha256`, `version`, `date`), `heaviest_unit`
(`unit`, `page_count`, `candidates`), `daily_verbs`, `daily_verb_storage_calls`,
`daily_verb_children`, `timings` (same 15 names in order with `runs_ms`, `median_ms`, `min_ms`,
`max_ms`), `load` (`unit`, `page_count`, `page1` and `last` with `storage_count`, `children`,
`trace_file`, `calls`, and `totals`), and `search_listing` (`command`, `calls`, `listing`,
`runs_ms`, `median_ms`, `min_ms`, `max_ms`, `output`, `wrapper_tap_file`). Paths inside the
worktree are recorded relative to the worktree root. `--merge` reads an existing before file,
overwrites only those census-owned fields, and writes `--out` (or the merge file).

## Search listing probe

The census runs `ctx unit search record --limit=20` once with `CTX_STORE_RESOLVER` pointing at
`storage-wave/bin/resolver-tap.ts`, `CENSUS_REAL_RESOLVER` pointing at the copy's
`.contexture/storage/scripts/driver-resolver`, `CENSUS_TAP_LOG` naming the probe tap file, and
`CTX_TEST_STORAGE_TRACE` naming the probe trace file. The wrapper runs the real resolver with the
same argv and stdin, writes the same stdout and stderr bytes, and exits with the same status, then
appends one line `{op, args, keys, stdout_bytes, stderr_bytes, rc}`. `keys` is the length of the
`keys` array of a list answer, null for any other answer. The trace must show exactly one
`store.list` call with args `["unit", ""]` (the whole unit namespace listing; the declarations are a
separate `record.list` call under `_decl/unit/`), and the tap file must hold exactly one matching
`store.list` line.
The wrapper adds a Bun process, so its wall is not used for timing; `search_listing` timing comes
from row 7's plain runs.

## count-log usage

```
bun storage-wave/count-log.ts <log-dir> --set=<everyday|release> [--out=<file>] [--ceiling-summary=<line>] [--counter-summary=<line>]
bun storage-wave/count-log.ts <log-dir> --machine-case [--out=<file>] [--last-report=<file>]
bun storage-wave/count-log.ts --self-test
```

`count-log.ts` reads every `worker-*.jsonl` file in the log folder in sorted order. Run headers
(`kind: "run"`) are skipped; call lines (`kind: "call"`) are counted. The project of a call file
maps as `tests/support/ceiling.ts` maps it: `tests/<project>/...` to `<project>`,
`extensions/<ext>/tests/...` to `<ext>`, and `tests/fixtures/worked-package/tests/...` to
`packages`; any other file refuses rc 1. Malformed JSONL, an unknown kind, an unknown field on a
run or call line, a bad `storage`, `storage_shim`, or `children` field all refuse rc 1 naming the
file and line (an absent `storage_shim` is allowed, so a step-seven log with no shim field counts
with zero shim entries). A log folder with no call lines exits rc 2. The shim fields in this tool
and its output are part of step one's historical evidence for `before.json`, never a new-run gate.

Set mode writes:

```
{set, wall_s, ceiling_summary_line, counter_summary_line,
 product_calls, storage_calls, child_starts, total_program_starts,
 calls_with_shim, storage_entries_equal, mismatch_calls,
 killed_shim_only_calls, killed_shim_only_lines,
 per_project: {<project>: {product_calls, storage_calls, child_starts, files}}}
```

`product_calls` counts call lines; `storage_calls` sums `storage.length` (null adds 0);
`child_starts` sums `children` (missing adds 0); `total_program_starts` is product plus child.
`calls_with_shim` counts call lines whose `storage_shim` is an array. When the counter `storage`
array has every shim line in the same order (ordered subsequence; extra counter lines allowed),
`storage_entries_equal` adds that shim array's length (the shim entries matched in order). When the
call was killed (non-null `signal`) and its matched shim lines form a prefix of `storage_shim`,
with its unmatched shim lines a trailing suffix after that prefix and none of them appearing
anywhere in `storage` outside the matched positions, `killed_shim_only_calls` increments by 1 and
`killed_shim_only_lines` by the unmatched trailing line count, and the call adds nothing to
`storage_entries_equal`. Any unmatched shim line on a non-killed call, a non-trailing unmatched
line on a killed call, or a killed reordered call with an unmatched shim line outside the matched
positions increments `mismatch_calls` and the tool exits rc 1 naming every mismatch. Missing or
reordered normal shim lines and a null `storage` beside a shim array are mismatches. `files` is the
distinct call file count per project. The set summary line prints the
product call, storage call, child start, storage entry equal, mismatch, killed shim-only call, and
killed shim-only line counts.
`wall_s` comes from `<log-dir>/wall.txt`; the two summary lines come from the flags, else from
`<log-dir>/ceiling-summary.txt` and `<log-dir>/counter-summary.txt` when present, else null.

Machine-case mode selects call lines whose file ends with `tests/engine/machine.test.ts`, reads the
test duration and full title for the case from `tests/.reports/last.json` (or `--last-report`),
and writes:

```
{file, full_title, product_calls, storage_calls, child_starts, total_program_starts,
 killed_shim_only_calls, killed_shim_only_lines,
 wall_ms, calls: [{file, args, storage, storage_count, children, width}], raw_log_dir, sha256}
```

`calls` keeps the call order of the log; `storage` is the counter array or null, `storage_count`
and `width` are its length, and `children` is the child count. `killed_shim_only_calls` and
`killed_shim_only_lines` apply the same killed-shim-only rule to the machine case's calls.
`raw_log_dir` is relative to the worktree root when inside it. `sha256` hashes the sorted worker
files as the concatenation of `<worker name>`, a NUL byte, and the file bytes. No matching call
lines exits rc 2; counter versus shim mismatches exit rc 1.

The machine-case raw path convention: the `raw_files` manifest role is
`storage-wave/results/raw/machine-case.json`. Write the machine-case JSON there with
`--out=storage-wave/results/raw/machine-case.json` or copy it there;
`storage-wave/results/machine-case.json` may stay as a convenience copy of the same bytes.
`check-before.ts` resolves the role at the `raw/` path and compares the `machine_case` block
against that raw file.

## Frozen before schema

`storage-wave/results/before.json` must carry exactly these top-level fields (an optional `note`
string is allowed):

- `schema`: `storage-wave-before/1`.
- `cut`: `624f5d85` (exact short cut or a commit starting with it).
- `branch_head`: 7 to 40 hex commit.
- `date`: non-empty ISO string.
- `binary`: `branch_sha256` (64 hex), `program_of_before_sha256` (64 hex), `branch_commit` (equal
  to `branch_head`).
- `machine`: `uname`, `cpu`, `load_average_before` (non-empty array of non-negative numbers),
  `binary_sha256` (equal to `binary.branch_sha256`), `version`, `date` (equal to `date`).
- `workspace`: `source`, `bytes`, `active_units` (positive), `closed_units`, `record_format: 2`,
  `extensions` (object of installed versions), `unit_namespace_key_count`.
- `heaviest_unit`: `unit`, `page_count`, `candidates` (object unit to page count); the selected
  unit must be the mechanical winner (largest count, bytewise tie break).
- `daily_verbs`: the 15 pinned rows in order with the pinned names and argv above.
- `daily_verb_storage_calls` and `daily_verb_children`: sums of the row fields, positive.
- `timings`: 15 rows in row order with `name`, 5 `runs_ms`, `median_ms`, `min_ms`, `max_ms`.
- `sets`: `fast` (set `everyday`) and `heavy` (set `release`), each the count-log set result under
  ordered-subsequence parity with `mismatch_calls: 0`, positive `product_calls`, `storage_calls`,
  `calls_with_shim`, and `storage_entries_equal` (at most `storage_calls`),
  `total_program_starts = product_calls + child_starts`, and per-project sums equal to totals.
  `killed_shim_only_calls` and `killed_shim_only_lines` are required non-negative integers with
  `killed_shim_only_calls` at most `calls_with_shim`, `killed_shim_only_lines` at least
  `killed_shim_only_calls`, and both zero together; killed shim-only calls do not contribute to
  `storage_entries_equal`.
- `load`: `unit` and `page_count` equal the heaviest unit block; `page1` (`storage_count`,
  `children`, `trace_file`, `calls`) and `last` (`page_number` equal to `page_count`,
  `storage_count`, `children`, `trace_file`, `calls`); `totals` with the sums of `storage_count`,
  `children`, and `calls`. Raw trace entries are `{op, args, writes?}`; calls may add readability
  fields, which are checked against the raw entry's `op`, `args`, and `writes`.
- `search_listing`: `command`, `calls`, `listing` (`op: store.list`, `args: ["unit", ""]`, `keys`
  equal to `workspace.unit_namespace_key_count`, `stdout_bytes`), 5 `runs_ms` and stats, `output`
  (`stdout_bytes`, `stdout_sha256`, `lines`), `wrapper_tap_file`.
- `machine_case`: the count-log machine-case result; `killed_shim_only_calls` and
  `killed_shim_only_lines` are required non-negative integers with `killed_shim_only_calls` at most
  `product_calls`, `killed_shim_only_lines` at least `killed_shim_only_calls`, and both zero
  together; `calls` sums must equal `storage_calls` and `child_starts`, `calls.length` must equal
  `product_calls`, and the block must equal the raw `raw/machine-case.json`.
- `windows_thread_handles`: `status` is `deferred-hosted` or `ran`, `inherited` is boolean or null,
  `handles_opened_by_library_inherited` is false or null, plus `command` and `notes`.
- `raw_files`: array of `{path, sha256}` inside the worktree; every file must exist and match its
  sha256, and the manifest must include the roles `raw/load-page1.trace.jsonl`,
  `raw/load-last.trace.jsonl`, `raw/search-listing.tap.jsonl`, `raw/search-listing.trace.jsonl`,
  `raw/machine-case.json`, `raw/trial.json`, `sets-fast.json`, and `sets-heavy.json`.
- `big_raw` (optional): array of `{path, sha256}` for the large scratch inputs left under
  `.contexture/tmp/` (the worker logs and the workspace copy); each path must stay under
  `.contexture/tmp`, exist, and match its sha256.

`raw/trial.json` is validated against the tracked trial shape: `command`; `get` and `batch` legs
each with `exit_code: 0`, `returned: false`, `markers` (`before` and `after` non-empty marker
strings, `before_present: true`, `after_present: false`), `stdout` and `stderr` strings, and
`control` (`exit_code: 0`, `stdout` and `stderr` strings, non-negative `stdout_bytes`,
`matches_child_answer: true`); top-level `ties` as a non-empty array of objects with non-empty `id`,
`file`, `symbol`, non-empty `cases` string array, and boolean `observed`; `hidden_ties` as an array
of objects with non-empty `id`, `file`, `symbol`, `cases` string array, boolean `observed`, and
optional non-empty `provisional_answer`; and `withdrawn` and `added` as string arrays.

Before provenance, design cost, and coverage gaps:

- `branch_head` and `binary.branch_commit` record the measurement head
  `b190a8d23dd387d6a60b94687cf2a4c6112f72c6` (short `b190a8d2`), not the freeze commit; the freeze
  commit is `97e67b0d`, with product sources identical after `b190a8d2` (only tools, docs, and
  results changed).
- R4 design cost: the resolver reads `store.batch` stdin to EOF at entry before early refusals
  (help, malformed flags, move freeze), so held or early-refused batches block until EOF; this
  keeps the stage placeholder visible for the held-stdin freeze case.
- Trial coverage gap: `raw/trial.json` ties omit `CTX_ROOT` read by the drawer workspace root and
  Windows `PATH`, `PATHEXT`, and `SystemRoot` program resolution; step two's ground lane must sweep
  environment reads and add them.

`check-before.ts` recomputes: the daily verb storage and children sums from the rows; the loads'
standing storage lines, storage counts, and traces from the raw trace files; the search listing
calls from the raw trace and its keys and bytes from the raw tap line; each set's totals from its
`per_project` and deep-equality of the before block against the raw set file; the machine case
totals from its calls and deep-equality against the raw machine-case file; and every raw file's
sha256 from disk.

```
bun storage-wave/check-before.ts [--before=<file>]
bun storage-wave/check-before.ts --self-test
```

## Gate checks

`bun storage-wave/gate.ts` runs from the worktree root and exits 0 only when all nine checks pass:

1. `cargo test --locked --manifest-path base/Cargo.toml -p ctx-storage count` (root).
2. `bun run test:harness storage-counter` (`tests/`), the exact-line library counter control.
3. `bun tests/support/counter-check.ts <log-fast>` (root), the library counter non-blind check:
   at least one call carries a nonempty `storage` array and `children` is measured from the log.
4. `bun tests/support/ceiling.ts --check --set=everyday --log=<log-fast>` and `--set=release
   --log=<log-heavy>` (root), both required; each prints product calls, storage calls, child
   starts and 69 row ceilings.
5. `bun tests/support/closed-list.ts` (root).
6. `bun run test:governance` (`tests/`).
7. `bun run typecheck` (`tests/`).
8. `bun storage-wave/check-before.ts` (root), the frozen step-one before form and its historical
   shim parity record.
9. `cargo check --all-targets --target x86_64-pc-windows-msvc` (`base/`).

Default logs are `.contexture/tmp/storage-inside-the-process/closing-five/log-fast` and
`closing-five/log-heavy`, the closing task five logged sets (the fresh fast base, the fresh
fast-2 variance run and the heavy base are kept under `closing-five/`); options
`--log-fast=<dir>`, `--log-heavy=<dir>`, `--before=<file>`, `--only=<id>[,<id>...]` narrow a run,
and `--self-test` checks the nine definitions, the pinned check commands and the closing-five
default log paths, and one planted bad before file without running a product. Step-seven's kept
logs remain under `.contexture/tmp/storage-inside-the-process/step-seven/` and step one's under
`.contexture/tmp/storage-inside-the-process/step-one/`.

## Step-four profile

`storage-wave/results/step-four-profile.json` records the step-four read-join profile against
`before.json` on a fresh migrated copy of the live drawer (read-only copy made with
`one-wave/results/round-two-instrument-mkcopy.sh`, worktree extensions reinstalled at format 1
through the branch binary, `ctx migrate` run on the copy alone). It carries the 15 daily rows with
the counter on and off (every row `counter_inert`), storage call lists and counts, children,
five-run timings beside `before_median_ms`, before.json equality per row, exact
`page_traces` for `unit-load-page1`, `unit-load-last`, `unit-board`, `unit-board` on the heaviest
unit, and `rhythm-list`, the `search_listing` trace derived without the resolver-tap wrapper
(`listing.keys` counted from the copy's `.contexture/units` `.md` files), the `machine_case`
block from `count-log.ts --machine-case`, `same_state` (the kept program of before, cut
624f5d85, against the head binary on the same copy: every row rc/stdout/stderr byte-equal), and
`remaining_repeated_reads` naming each repeat the last page still makes with its reason. The live
drawer grew after `before.json` froze, so before.json hashes differ on rows whose data grew
(for example the one-wave entry batches 240+150 = 390 keys in the traced page against 240+109 =
349 before); `same_state` is the equality proof for the code, and the recorded traces show the
key counts.

## Two-versions proof: last round's merge and earlier history

`storage-wave/two-versions.ts` proves that the program of before and the new branch program write
one workspace at once, kills included, each way, and lose nothing. At the last round's merge the
program of before is `ctx-a8096ef9`, a release build of main's merged commit `a8096ef9`, at sha256
`12e1d6af9ef098fb1e0ba17359cfb7e1d1cca9e57781c4ebb97d15b2508ccffe`, kept read-only (mode 0444)
beside the untouched kept history binaries `ctx-a3bf6b29` at sha256
`64c28ba7f3035013040912373e68ff0e31dee3ac0dbdacf42048f96e32329c93` and step-five's
`ctx-624f5d85` at sha256
`97d5616446f4526f83d91bd3e0ec0ec7797d0b683488b2389fefdde722dd4b25`. Step five's result,
`storage-wave/results/step-five-two-versions.json`, stays as history at the cut `624f5d85` pin;
`storage-wave/results/closing-two-versions.json` is the last round's merge result at the
`a8096ef9` pin. The tool runs from the worktree root, verifies the before sha256, keeps the before
binary read-only and unchanged, stages everything under `--scratch` in `.contexture/tmp`, refuses
any path outside the worktree with rc 2, never touches the live drawer, binds no extensions or
hooks, and removes its scratch after the run (`--keep-scratch` keeps it for a probe). All child environments are built fresh per command with
`PATH`, `HOME`, `USER`, `TZ`, `LC_ALL`, `TMPDIR`, `TEMP`, and `TMP` inside the run scratch and
`CTX_CEILING_DIRECTORIES` at the workspace; no `CTX_DIR`, `CTX_ROOT`, `CTX_STORE_ROOT`, `CTX_HELP`,
`CTX_STORAGE_MOVE`, or `CTX_SCRATCH_ROOT` reaches a child.

Two program trees are staged as plain copies, never links: `trees/old` copies the before binary and
`trees/new` copies the branch binary, each as the eight entry names `ctx`, `driver-resolver`,
`driver`, `data`, `store-data`, `store-clear`, `store-move`, and `driver-behavior`. The template
format-2 workspace holds `.contexture/config` with `record.format: 2`, the `notes` module namespace
at `.contexture/notes` with key `<p...>`, the `notes` store container declaration in the store
namespace, the unit, scope, and note declaration records and the demo unit record, seeded notes
keys (`seed-get`, `seed-del`, `seed-list-a`, `seed-list-b`, `old-del`, `new-del`), and a plain copy
of the before binary at `.contexture/storage/drivers/posix/driver` for the old resolver child. The
old side is invoked from the old tree with `CTX_STORE_RESOLVER=<old tree>/driver-resolver` (and its
old resolver starts the workspace driver copy); the new side is invoked from the new tree with
`CTX_STORE_RESOLVER` unset and calls the file driver in process.

The legs:

- Solo: each of `store.put`, `store.get`, `store.list`, `store.delete`, and `store.batch` runs
  through the tree's `driver-resolver` entry on fresh old and new copies, and one unit write,
  `ctx unit note add demo --what=hello from two-versions --about=none`, runs through `ctx` on each
  side. Old and new must match rc, stdout bytes, stderr bytes, and final record tree bytes.
- Concurrent: each writer runs `store.put` twice, deletes its own seeded key, and runs one
  `store.batch` of 800 disjoint puts on the `notes` namespace. Five rounds run for the normal
  drawer tmp and five more for the fallback tmp leg, where `.contexture/tmp` is chmod 0555 and both
  writers share `TMPDIR/contexture-$USER`; start order alternates old first and new first. Each
  writer's exit codes, stdout, and stderr must equal its exact solo reference; the final record
  tree must equal the sequential reference tree; all 1608 keys must hold their exact bytes; old
  must read new's writes and new must read old's with equal bytes; no lock folder and no
  `store-batch.*` stage may remain; the writer spans overlap in time (about 133 ms on this Mac).
- Old killed, new recovers: the old tree's `driver-resolver store.batch notes` runs two puts with
  `CTX_BATCH_TEST_STOP=action:1`; once the stage log exists and action 1 took effect, its process
  group is killed by SIGKILL. The lock folder with the old pid and the stage must remain. The new
  tree's put and two-action batch must exit 0 with exact solo bytes, the killed actions must be
  all-or-nothing (both rolled back), the new writes must be present exact, no lock or stage may
  remain, and old and new reads must match.
- New killed, old recovers: the symmetric case, killing the new tree's batch at action 1 and
  recovering with the old tree's put and batch.
- Disk form interchange: the lock pid file and the stage log header left by each killed process
  before recovery are parsed and compared: header `posix-batch 1 <pid> notes <escaped ws>` with
  five space separated fields, version token 1, namespace `notes`, one pid field plus newline in
  the lock pid file, lock entries `['pid']`, and the same stage entries for old and new.

The record tree hash covers every file under the workspace except `.contexture/tmp`; the raw
driver rows compare exact bytes. Record-plan rows carry wall-clock timestamps (`unit.note-add`
writes `_born` and `_changed`), so their normalized tree replaces RFC3339 UTC timestamps with
`<TIMESTAMP>` and `fingerprint:` hash lines with `<FINGERPRINT>`, while rc, stdout, and stderr
still compare exact bytes. The results JSON records the binary sha256s, environment, every
command, per-row tree hashes, per-leg checks, timings, writer spans, killed forms, `checks`
(`green` 91 and `red` 0 for a full run), `provenance`, `failures`, and `all_green`.

Two tracked results sit side by side. `storage-wave/results/step-five-two-versions.json` is step
five's history, measured at product code head and commit `c75cfb06`
(`provenance.measurement_head`) with the run pinned to `ctx-624f5d85`; the after binary was a
release build of `ctx` at that head, sha256
`2d0a5bf5e5301478f287aee2e67f974d049f14cb2db0cee6f7016c346c48a11b` (8,202,960 bytes), and the
hardening commit that landed it changed only `storage-wave/two-versions.ts`,
`storage-wave/README.md`, and the result file, and never product source. The closing task one
result at merge commit `c14e2d5d` (`provenance.measurement_head`, pinned to `ctx-a3bf6b29`, after
binary sha256 `f4567abc659ca2efaed250d39aeb740c7c37a3a077ce84889bb958ea2d9b90c4`) stands as
history in git. The last round's merge result `storage-wave/results/closing-two-versions.json`
was measured at merge commit `bd170877` (`provenance.measurement_head`) with the run pinned to
`ctx-a8096ef9`; the after binary is the release build of `ctx` at that head, sha256
`b0f656db566c4c6873e9ca6af49091dd9ef14f645ec313c3d2495b194de3564f` (8,702,992 bytes), the before
binary stayed read-only at sha256 `12e1d6af9ef098fb1e0ba17359cfb7e1d1cca9e57781c4ebb97d15b2508ccffe`,
and the commit landing the adapted tool, this README, and the result changes only
`storage-wave/two-versions.ts`, `storage-wave/README.md`, and the result file, and never product
source. Both full runs exited 0 with 91 green check lines and 0 red (`checks.green` 91,
`checks.red` 0); the last round's merge run result sha256 is
`9316c41076c85fd09779ce7e47e7c933f4098d6f3c56273f710adb1f565dc03d`, and `--self-test` exited 0
with 10 green self-test readings and 0 red.

```
bun storage-wave/two-versions.ts --before=.contexture/tmp/storage-inside-the-process/program-of-before/ctx-a8096ef9 --after=<merged branch ctx> --scratch=.contexture/tmp/lr3-merge-build/two-versions --out=storage-wave/results/closing-two-versions.json
bun storage-wave/two-versions.ts --dry-run --before=<ctx-a8096ef9> --after=<merged branch ctx> --scratch=<dir under .contexture/tmp>
bun storage-wave/two-versions.ts --self-test
bun storage-wave/two-versions.ts --before=<ctx-a8096ef9> --after=<merged branch ctx> --scratch=<dir> --only=concurrent
```

`--dry-run` prints the planned commands and invokes no product; `--self-test` checks path refusal
(rc 2 outside the worktree and outside `.contexture/tmp`), before sha256 mismatch, missing after,
header and pid parsing, clock normalization, batch payload encoding, and the dry-run plan without
invoking any product; `--only=<solo,concurrent,kills,forms>` narrows the legs and writes no results
file unless `--out` is given, which is how planted product copies are read red then green. Step
five's command used the same forms with `ctx-624f5d85` as `--before` and
`step-five-two-versions.json` as `--out` when the pin named that binary; the current pin names
`ctx-a8096ef9`. The harness fault plants applied in step five's scratch product copy were: new
driver skipping the disk namespace lock (concurrent red: old writer refused rc 2 and lost writes in
4 of 10 rounds), new recovery treating foreign dead-pid stages as live (old killed new recovers
red: recovery rc 2, stage and killed key remained; new killed old recovers stayed green), and new
batch header version token changed to `posix-batch 2` (kill and disk form legs red: version 2, old
and new left different forms); each restored source rebuilt and read green.

## Self-tests

Run from the worktree root, all without invoking product code:

```
bun storage-wave/census.ts --self-test
bun storage-wave/count-log.ts --self-test
bun storage-wave/check-before.ts --self-test
bun storage-wave/gate.ts --self-test
bun storage-wave/bin/resolver-tap.ts --self-test
bun tests/support/counter-check.ts --self-test
```

Each self-test prints one line per check or plant with its green or red reading and exits 0 only
when every reading is green. Scratch fixtures live under
`.contexture/tmp/build-census-tools/<tool>-selftest/` and are removed with the lane's scratch.
